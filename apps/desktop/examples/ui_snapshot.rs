//! Throwaway visual check: renders demo screens offscreen to PNG.
//! cargo run --locked -p serein --features demo --example ui_snapshot -- <out dir>
use eframe::{egui, egui_wgpu, wgpu};

const SIZE: egui::Vec2 = egui::vec2(1280.0, 800.0);
const COMPACT: egui::Vec2 = egui::vec2(900.0, 600.0);
const PPP: f32 = 1.5;

struct Gpu {
	device: wgpu::Device,
	queue: wgpu::Queue,
	renderer: egui_wgpu::Renderer,
	/// Logical size of the frame being captured; a run can switch to the compact layout.
	size: egui::Vec2,
}

fn block<F: std::future::Future>(future: F) -> F::Output {
	tokio::runtime::Builder::new_current_thread()
		.build()
		.unwrap()
		.block_on(future)
}

impl Gpu {
	fn new() -> Self {
		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
		let adapter =
			block(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).unwrap();
		let (device, queue) =
			block(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
		let renderer = egui_wgpu::Renderer::new(
			&device,
			wgpu::TextureFormat::Rgba8Unorm,
			egui_wgpu::RendererOptions::default(),
		);
		Self {
			device,
			queue,
			renderer,
			size: SIZE,
		}
	}

	fn save(
		&mut self,
		ctx: &egui::Context,
		output: egui::FullOutput,
		textures: &mut egui::TexturesDelta,
		path: &str,
	) {
		let mut textures = std::mem::take(textures);
		for (id, deltas) in &textures.set {
			for delta in deltas {
				self.renderer
					.update_texture(&self.device, &self.queue, *id, delta);
			}
		}
		let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
		let size = self.size;
		let (width, height) = ((size.x * PPP) as u32, (size.y * PPP) as u32);
		let screen = egui_wgpu::ScreenDescriptor {
			size_in_pixels: [width, height],
			pixels_per_point: PPP,
		};
		let extent = wgpu::Extent3d {
			width,
			height,
			depth_or_array_layers: 1,
		};
		let texture = self.device.create_texture(&wgpu::TextureDescriptor {
			label: None,
			size: extent,
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format: wgpu::TextureFormat::Rgba8Unorm,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
			view_formats: &[],
		});
		let view = texture.create_view(&Default::default());
		let mut encoder = self.device.create_command_encoder(&Default::default());
		let mut commands =
			self.renderer
				.update_buffers(&self.device, &self.queue, &mut encoder, &jobs, &screen);
		{
			let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: None,
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view: &view,
					resolve_target: None,
					ops: wgpu::Operations {
						load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
						store: wgpu::StoreOp::Store,
					},
					depth_slice: None,
				})],
				depth_stencil_attachment: None,
				occlusion_query_set: None,
				timestamp_writes: None,
				multiview_mask: None,
			});
			self.renderer
				.render(&mut pass.forget_lifetime(), &jobs, &screen);
		}
		let row = wgpu::util::align_to(width * 4, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
		let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
			label: None,
			size: u64::from(row * height),
			usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
			mapped_at_creation: false,
		});
		encoder.copy_texture_to_buffer(
			texture.as_image_copy(),
			wgpu::TexelCopyBufferInfo {
				buffer: &buffer,
				layout: wgpu::TexelCopyBufferLayout {
					offset: 0,
					bytes_per_row: Some(row),
					rows_per_image: None,
				},
			},
			extent,
		);
		commands.push(encoder.finish());
		self.queue.submit(commands);
		buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
		self.device
			.poll(wgpu::PollType::wait_indefinitely())
			.unwrap();
		let mapped = buffer.slice(..).get_mapped_range().unwrap();
		let mut pixels = Vec::with_capacity((width * height * 4) as usize);
		for line in mapped.chunks(row as usize) {
			pixels.extend_from_slice(&line[..(width * 4) as usize]);
		}
		image::RgbaImage::from_raw(width, height, pixels)
			.unwrap()
			.save(path)
			.unwrap();
		for id in &textures.free {
			self.renderer.free_texture(id);
		}
		textures.clear();
		println!("wrote {path}");
	}
}

fn find_text(shapes: &[egui::epaint::ClippedShape], wanted: &str) -> Option<egui::Pos2> {
	fn walk(shape: &egui::Shape, wanted: &str) -> Option<egui::Pos2> {
		match shape {
			egui::Shape::Text(text) if text.galley.job.text.trim() == wanted => {
				Some(egui::Rect::from_min_size(text.pos, text.galley.size()).center())
			}
			egui::Shape::Vec(shapes) => shapes.iter().find_map(|shape| walk(shape, wanted)),
			_ => None,
		}
	}
	shapes.iter().rev().find_map(|clipped| {
		walk(&clipped.shape, wanted).filter(|pos| clipped.clip_rect.contains(*pos))
	})
}

struct Run {
	ctx: egui::Context,
	state: client_core::State,
	view: ui::MessagingUi,
	size: egui::Vec2,
	time: f64,
	step: f32,
	last: Vec<egui::epaint::ClippedShape>,
	textures: egui::TexturesDelta,
}

impl Run {
	fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
		self.time += f64::from(self.step);
		let mut raw = egui::RawInput {
			screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
			time: Some(self.time),
			predicted_dt: self.step,
			focused: true,
			events,
			..Default::default()
		};
		raw.viewports
			.entry(egui::ViewportId::ROOT)
			.or_default()
			.native_pixels_per_point = Some(PPP);
		let (state, view) = (&mut self.state, &mut self.view);
		let mut output = self.ctx.run_ui(raw, |ui| {
			let _ = view.show(ui, state);
		});
		self.textures
			.append(std::mem::take(&mut output.textures_delta));
		self.last = output.shapes.clone();
		output
	}

	fn settle(&mut self) -> egui::FullOutput {
		for _ in 0..6 {
			let _ = self.frame(Vec::new());
		}
		self.frame(Vec::new())
	}

	fn click(&mut self, label: &str, button: egui::PointerButton) -> bool {
		let Some(pos) = find_text(&self.last, label) else {
			eprintln!("no text {label:?} on screen");
			return false;
		};
		let modifiers = egui::Modifiers::default();
		let _ = self.frame(vec![egui::Event::PointerMoved(pos)]);
		let _ = self.frame(vec![egui::Event::PointerButton {
			pos,
			button,
			pressed: true,
			modifiers,
		}]);
		let _ = self.frame(vec![egui::Event::PointerButton {
			pos,
			button,
			pressed: false,
			modifiers,
		}]);
		true
	}

	fn escape(&mut self) {
		let _ = self.frame(vec![egui::Event::Key {
			key: egui::Key::Escape,
			physical_key: None,
			pressed: true,
			repeat: false,
			modifiers: egui::Modifiers::default(),
		}]);
		let _ = self.settle();
	}
}

fn main() {
	let out = std::env::args().nth(1).expect("output directory");
	let ctx = egui::Context::default();
	ui::fonts::install(&ctx);
	ui::design::apply(&ctx);
	let mut view = ui::MessagingUi::default();
	view.set_built_in_plugins(None);
	let mut run = Run {
		ctx: ctx.clone(),
		state: test_support::demo_state(),
		view,
		size: SIZE,
		time: 0.0,
		step: 0.25,
		last: Vec::new(),
		textures: Default::default(),
	};
	for theme in [egui::Theme::Dark, egui::Theme::Light] {
		ctx.style_mut_of(theme, |style| style.animation_time = 0.15);
	}
	let mut gpu = Gpu::new();
	let output = run.settle();
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/1-main.png"),
	);

	run.view.open_settings();
	let _ = run.settle();
	run.click("Plugins", egui::PointerButton::Primary);
	let output = run.settle();
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/2-plugins.png"),
	);

	let animation_time =
		if std::env::var_os("MELON_REDUCE_MOTION").as_deref() == Some(std::ffi::OsStr::new("1")) {
			0.0
		} else {
			0.15
		};
	for theme in [egui::Theme::Dark, egui::Theme::Light] {
		ctx.style_mut_of(theme, |style| style.animation_time = animation_time);
	}
	run.step = 1.0 / 60.0;
	let before = run.view.built_in_on("always-expand-roles");
	assert!(run.click("AlwaysExpandRoles", egui::PointerButton::Primary));
	assert_ne!(run.view.built_in_on("always-expand-roles"), before);
	for _ in 0..4 {
		let _ = run.frame(Vec::new());
	}
	let output = run.frame(Vec::new());
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/7-switch-in-flight.png"),
	);
	run.step = 0.25;
	let output = run.settle();
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/8-switch-settled.png"),
	);
	run.escape();
	let mut ids = run.view.built_in_plugin_ids();
	ids.push(ui::BUILT_IN_PERFORMANCE_OVERLAY.to_owned());
	run.view.set_built_in_plugins(Some(&ids));
	run.view.set_memory_footprint(Some(180 * 1024 * 1024));
	let output = run.settle();
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/3-overlay.png"),
	);

	let guild = run
		.state
		.guilds
		.first()
		.map(|guild| guild.name.clone())
		.unwrap_or_default();
	for (label, file) in [
		("", "4-server-menu"),
		("Server info", "5-server-info"),
		("View permissions", "6-permissions"),
	] {
		if !run.click(&guild, egui::PointerButton::Primary) {
			break;
		}
		let output = run.settle();
		if label.is_empty() {
			gpu.save(
				&ctx,
				output,
				&mut run.textures,
				&format!("{out}/{file}.png"),
			);
			run.escape();
			continue;
		}
		if run.click(label, egui::PointerButton::Primary) {
			let output = run.settle();
			gpu.save(
				&ctx,
				output,
				&mut run.textures,
				&format!("{out}/{file}.png"),
			);
		}
		run.escape();
	}

	// Mid-animation frames at 60 fps: `frames` steps after the action.
	let flight = |run: &mut Run, gpu: &mut Gpu, name: &str, frames: usize| {
		for _ in 0..frames {
			let _ = run.frame(Vec::new());
		}
		let output = run.frame(Vec::new());
		gpu.save(
			&ctx,
			output,
			&mut run.textures,
			&format!("{out}/{name}.png"),
		);
		run.step = 0.25;
	};
	let _ = run.settle();
	run.step = 1.0 / 60.0;
	if run.click(&guild, egui::PointerButton::Primary) {
		flight(&mut run, &mut gpu, "m1-menu-opening", 2);
		let _ = run.settle();
		let _ = run.frame(vec![egui::Event::Key {
			key: egui::Key::Escape,
			physical_key: None,
			pressed: true,
			repeat: false,
			modifiers: egui::Modifiers::default(),
		}]);
		flight(&mut run, &mut gpu, "m2-menu-closing", 1);
		let _ = run.settle();
	}
	run.step = 1.0 / 60.0;
	if run.click("long-form", egui::PointerButton::Primary) {
		flight(&mut run, &mut gpu, "m3-channel-glide", 3);
		let _ = run.settle();
	}
	run.step = 1.0 / 60.0;
	run.view.open_settings();
	flight(&mut run, &mut gpu, "m4-settings-opening", 3);
	let _ = run.settle();
	run.step = 1.0 / 60.0;
	if run.click("Appearance", egui::PointerButton::Primary) {
		flight(&mut run, &mut gpu, "m5-settings-glide", 3);
		let output = run.settle();
		gpu.save(
			&ctx,
			output,
			&mut run.textures,
			&format!("{out}/m6-appearance.png"),
		);
	}

	// Remaining settings pages at the wide size, then the same app at 900x600 where the
	// sidebar, member list and settings shell all have less room.
	run.step = 0.25;
	for (label, file) in [
		("Voice & Video", "9-settings-voice"),
		("Updates", "10-settings-updates"),
		("Chat", "11-settings-chat"),
		("Notifications", "12-settings-notifications"),
	] {
		if run.click(label, egui::PointerButton::Primary) {
			let output = run.settle();
			gpu.save(
				&ctx,
				output,
				&mut run.textures,
				&format!("{out}/{file}.png"),
			);
		}
	}
	run.escape();

	// A member's profile popout from the conversation's member list.
	if run.click("Avery", egui::PointerButton::Primary) {
		let output = run.settle();
		gpu.save(
			&ctx,
			output,
			&mut run.textures,
			&format!("{out}/13-profile.png"),
		);
		run.escape();
	}

	// The search pane over the conversation.
	if run.click("Search this conversation", egui::PointerButton::Primary) {
		let _ = run.frame(vec![egui::Event::Text("plan".into())]);
		let output = run.settle();
		gpu.save(
			&ctx,
			output,
			&mut run.textures,
			&format!("{out}/14-search.png"),
		);
		run.escape();
	}

	run.size = COMPACT;
	gpu.size = COMPACT;
	let output = run.settle();
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/15-compact-main.png"),
	);
	run.view.open_settings();
	let output = run.settle();
	gpu.save(
		&ctx,
		output,
		&mut run.textures,
		&format!("{out}/16-compact-settings.png"),
	);
	run.escape();
}
