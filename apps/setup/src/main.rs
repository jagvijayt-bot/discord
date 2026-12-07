//! Melon Discord Setup: the branded window around the NSIS installer it carries.
//!
//! With any command-line argument (for example `/S`) no window opens. The arguments go to the
//! NSIS installer unchanged, so silent and scripted installs behave exactly as before.

#![windows_subsystem = "windows"]

use std::{
	ffi::OsString,
	path::{Path, PathBuf},
	process::{Command, ExitCode},
	sync::{Arc, Mutex},
	time::{Duration, Instant},
};

use eframe::egui::{
	self, Align2, Color32, CursorIcon, FontFamily, FontId, Key, Painter, Pos2, Rect, Sense, Shape,
	Stroke, StrokeKind, TextureHandle, TextureOptions, ViewportCommand, pos2, vec2,
};

const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.exe"));
const VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_EXE: &str = "Melon Discord.exe";
const UNINSTALL_KEY: &str =
	r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Melon Discord";
const ICON: &[u8] = include_bytes!("../../../assets/brand/melon-icon-rounded-1024.png");
const INTER: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
const WINDOW: egui::Vec2 = vec2(420.0, 520.0);
const ICON_SIZE: f32 = 128.0;

fn main() -> ExitCode {
	let args: Vec<OsString> = std::env::args_os().skip(1).collect();
	if !args.is_empty() {
		return exit_code(run_payload(&args, None));
	}
	let (rgba, size) = decode_icon(64);
	let options = eframe::NativeOptions {
		viewport: egui::ViewportBuilder::default()
			.with_title("Melon Discord Setup")
			.with_inner_size(WINDOW)
			.with_resizable(false)
			.with_maximize_button(false)
			.with_icon(egui::IconData {
				rgba,
				width: size,
				height: size,
			}),
		centered: true,
		wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
			wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(gpu_setup()),
			..Default::default()
		},
		..Default::default()
	};
	let shown = eframe::run_native(
		"Melon Discord Setup",
		options,
		Box::new(|cc| Ok(Box::new(Setup::new(&cc.egui_ctx)))),
	);
	match shown {
		Ok(()) => ExitCode::SUCCESS,
		// No usable GPU: fall back to the plain NSIS wizard rather than failing.
		Err(_) => exit_code(run_payload(&[], None)),
	}
}

/// Same backend rule as the app (apps/desktop/src/gpu.rs): Intel's Vulkan driver crashes on
/// start-up on some Windows PCs, so Windows uses DirectX 12 with OpenGL as the fallback.
fn gpu_setup() -> eframe::egui_wgpu::WgpuSetupCreateNew {
	let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
	if cfg!(target_os = "windows") && eframe::wgpu::Backends::from_env().is_none() {
		setup.instance_descriptor.backends =
			eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::GL;
	}
	setup
}

fn exit_code(result: Result<(), Failure>) -> ExitCode {
	match result {
		Ok(()) => ExitCode::SUCCESS,
		Err(failure) => ExitCode::from(failure.code.clamp(1, 255) as u8),
	}
}

// ---------------------------------------------------------------------------------------------
// Installing

struct Failure {
	code: i32,
	message: String,
}

impl Failure {
	fn new(code: i32, message: impl Into<String>) -> Self {
		Self {
			code,
			message: message.into(),
		}
	}
}

#[derive(Default)]
struct Shared {
	/// Installed bytes over expected bytes. Only known for a fresh install.
	measured: Option<f32>,
	outcome: Option<Result<(), String>>,
}

struct Watch {
	shared: Arc<Mutex<Shared>>,
	ctx: egui::Context,
	dir: PathBuf,
	expected: u64,
}

/// Unpacks the NSIS installer to %TEMP%, runs it with `args`, waits, and deletes it again.
fn run_payload(args: &[OsString], watch: Option<&Watch>) -> Result<(), Failure> {
	if PAYLOAD.is_empty() {
		return Err(Failure::new(
			1,
			"This preview build has no installer inside.",
		));
	}
	let path = std::env::temp_dir().join(format!(
		"melon-discord-{VERSION}-{}-setup.exe",
		std::process::id()
	));
	std::fs::write(&path, PAYLOAD)
		.map_err(|error| Failure::new(1, format!("Setup couldn't unpack its files: {error}.")))?;
	let result = wait_for(&path, args, watch);
	let _ = std::fs::remove_file(&path);
	result
}

fn wait_for(path: &Path, args: &[OsString], watch: Option<&Watch>) -> Result<(), Failure> {
	let mut child = Command::new(path)
		.args(args)
		.spawn()
		.map_err(|error| Failure::new(1, format!("Setup couldn't start: {error}.")))?;
	let mut measured_at = Instant::now();
	loop {
		match child.try_wait() {
			Ok(Some(status)) => return outcome(status.code()),
			Ok(None) => {}
			Err(error) => {
				return Err(Failure::new(
					1,
					format!("Setup stopped responding: {error}."),
				));
			}
		}
		if let Some(watch) = watch.filter(|watch| watch.expected > 0)
			&& measured_at.elapsed() >= Duration::from_millis(300)
		{
			measured_at = Instant::now();
			let fraction = dir_size(&watch.dir) as f32 / watch.expected as f32;
			watch.shared.lock().unwrap().measured = Some(fraction.min(1.0));
			watch.ctx.request_repaint();
		}
		std::thread::sleep(Duration::from_millis(100));
	}
}

fn outcome(code: Option<i32>) -> Result<(), Failure> {
	match code {
		Some(0) => Ok(()),
		Some(2) => Err(Failure::new(
			2,
			"A file is still in use. Close Melon Discord, then try again.",
		)),
		Some(code) => Err(Failure::new(
			code,
			format!("Setup stopped with error {code}."),
		)),
		None => Err(Failure::new(1, "Setup was stopped before it finished.")),
	}
}

fn dir_size(path: &Path) -> u64 {
	std::fs::read_dir(path)
		.into_iter()
		.flatten()
		.flatten()
		.map(|entry| match entry.file_type() {
			Ok(kind) if kind.is_dir() => dir_size(&entry.path()),
			_ => entry.metadata().map_or(0, |metadata| metadata.len()),
		})
		.sum()
}

// ---------------------------------------------------------------------------------------------
// The existing install, from the uninstall entry the NSIS installer writes

struct Installed {
	version: String,
	dir: PathBuf,
}

fn installed() -> Option<Installed> {
	let version = registry_value("DisplayVersion")?;
	let dir = registry_value("InstallLocation")
		.map(PathBuf::from)
		.filter(|dir| dir.join(APP_EXE).is_file())
		.unwrap_or_else(default_dir);
	Some(Installed { version, dir })
}

fn default_dir() -> PathBuf {
	std::env::var_os("LOCALAPPDATA")
		.map(PathBuf::from)
		.unwrap_or_default()
		.join("Programs")
		.join("Melon Discord")
}

// shortcut: reg.exe prints in the OEM code page, so a non-ASCII InstallLocation fails the
// is_file check above and falls back to the default folder. Read the registry directly if
// custom folders with such names show up.
fn registry_value(name: &str) -> Option<String> {
	let mut command = Command::new("reg");
	command.args(["query", UNINSTALL_KEY, "/v", name]);
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		command.creation_flags(CREATE_NO_WINDOW);
	}
	let output = command
		.output()
		.ok()
		.filter(|output| output.status.success())?;
	parse_registry(&String::from_utf8_lossy(&output.stdout), name)
}

fn parse_registry(text: &str, name: &str) -> Option<String> {
	text.lines().find_map(|line| {
		let rest = line.trim().strip_prefix(name)?;
		// The name must end here: "DisplayVersion" must not match "DisplayVersionX".
		let value = rest
			.strip_prefix(char::is_whitespace)?
			.trim_start()
			.strip_prefix("REG_SZ")?;
		let value = value.trim();
		(!value.is_empty()).then(|| value.to_owned())
	})
}

// ---------------------------------------------------------------------------------------------
// Window

#[derive(Clone, PartialEq)]
enum Page {
	Welcome,
	Installing,
	Done,
	Failed(String),
}

struct Setup {
	page: Page,
	page_since: Instant,
	started: Instant,
	icon: TextureHandle,
	installed: Option<Installed>,
	desktop: bool,
	startup: bool,
	shared: Arc<Mutex<Shared>>,
}

struct Palette {
	bg: Color32,
	raised: Color32,
	line: Color32,
	ink: Color32,
	ink2: Color32,
	accent: Color32,
	on_accent: Color32,
	track: Color32,
}

/// Colours lifted from the icon itself: its near-black tile, rind greens and cream.
fn palette(dark: bool) -> Palette {
	if dark {
		Palette {
			bg: Color32::from_rgb(0x0B, 0x0F, 0x0B),
			raised: Color32::from_rgb(0x15, 0x1B, 0x15),
			line: Color32::from_rgb(0x23, 0x2B, 0x22),
			ink: Color32::from_rgb(0xEE, 0xF0, 0xE8),
			ink2: Color32::from_rgb(0xA3, 0xAB, 0x9B),
			accent: Color32::from_rgb(0x8F, 0xD1, 0x4F),
			on_accent: Color32::from_rgb(0x0B, 0x0F, 0x0B),
			track: Color32::from_rgb(0x1E, 0x26, 0x1D),
		}
	} else {
		Palette {
			bg: Color32::from_rgb(0xF6, 0xF7, 0xF2),
			raised: Color32::WHITE,
			line: Color32::from_rgb(0xDA, 0xDD, 0xD3),
			ink: Color32::from_rgb(0x14, 0x1A, 0x14),
			ink2: Color32::from_rgb(0x5A, 0x63, 0x56),
			accent: Color32::from_rgb(0x3F, 0x7F, 0x26),
			on_accent: Color32::WHITE,
			track: Color32::from_rgb(0xE3, 0xE7, 0xDC),
		}
	}
}

fn semibold(size: f32) -> FontId {
	FontId::new(size, FontFamily::Name("semibold".into()))
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
	let lerp = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
	Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn ease_out_back(t: f32) -> f32 {
	let (c1, c3) = (1.70158, 2.70158);
	1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

fn decode_icon(size: u32) -> (Vec<u8>, u32) {
	let image = image::load_from_memory_with_format(ICON, image::ImageFormat::Png)
		.expect("bundled icon is a PNG")
		.into_rgba8();
	let image = image::imageops::resize(&image, size, size, image::imageops::FilterType::Triangle);
	(image.into_raw(), size)
}

impl Setup {
	fn new(ctx: &egui::Context) -> Self {
		let mut fonts = egui::FontDefinitions::default();
		fonts
			.font_data
			.insert("inter".into(), Arc::new(egui::FontData::from_static(INTER)));
		fonts.font_data.insert(
			"inter-semibold".into(),
			Arc::new(egui::FontData::from_static(INTER_SEMIBOLD)),
		);
		if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
			family.insert(0, "inter".into());
		}
		let mut bold = vec!["inter-semibold".to_owned()];
		bold.extend(
			fonts
				.families
				.get(&FontFamily::Proportional)
				.cloned()
				.unwrap_or_default(),
		);
		fonts
			.families
			.insert(FontFamily::Name("semibold".into()), bold);
		ctx.set_fonts(fonts);

		let (rgba, size) = decode_icon(384);
		let image = egui::ColorImage::from_rgba_unmultiplied([size as usize; 2], &rgba);
		let icon = ctx.load_texture("melon-icon", image, TextureOptions::LINEAR);
		Self {
			page: Page::Welcome,
			page_since: Instant::now(),
			started: Instant::now(),
			icon,
			installed: installed(),
			desktop: true,
			startup: false,
			shared: Arc::default(),
		}
	}

	fn go(&mut self, page: Page) {
		self.page = page;
		self.page_since = Instant::now();
	}

	fn target_dir(&self) -> PathBuf {
		self.installed
			.as_ref()
			.map_or_else(default_dir, |installed| installed.dir.clone())
	}

	fn install(&mut self, ctx: &egui::Context) {
		let fresh = self.installed.is_none();
		let mut args: Vec<OsString> = vec!["/S".into(), "/NOLAUNCH".into()];
		if fresh {
			args.push(
				if self.desktop {
					"/DESKTOP"
				} else {
					"/NODESKTOP"
				}
				.into(),
			);
			args.push(
				if self.startup {
					"/STARTUP"
				} else {
					"/NOSTARTUP"
				}
				.into(),
			);
		}
		*self.shared.lock().unwrap() = Shared::default();
		let expected = if fresh {
			option_env!("MELON_SETUP_INSTALLED_BYTES")
				.and_then(|bytes| bytes.parse().ok())
				.unwrap_or(0)
		} else {
			0
		};
		let watch = Watch {
			shared: Arc::clone(&self.shared),
			ctx: ctx.clone(),
			dir: self.target_dir(),
			expected,
		};
		std::thread::spawn(move || {
			let outcome = if PAYLOAD.is_empty() {
				preview(&watch);
				Ok(())
			} else {
				run_payload(&args, Some(&watch)).map_err(|failure| failure.message)
			};
			watch.shared.lock().unwrap().outcome = Some(outcome);
			watch.ctx.request_repaint();
		});
		self.started = Instant::now();
		self.go(Page::Installing);
	}

	fn open_app(&self, ctx: &egui::Context) {
		if !PAYLOAD.is_empty() {
			let dir = self.target_dir();
			let _ = Command::new(dir.join(APP_EXE)).current_dir(&dir).spawn();
		}
		ctx.send_viewport_cmd(ViewportCommand::Close);
	}

	fn uninstall(&self, ctx: &egui::Context) {
		if !PAYLOAD.is_empty() {
			let _ = Command::new(self.target_dir().join("uninstall.exe")).spawn();
		}
		ctx.send_viewport_cmd(ViewportCommand::Close);
	}

	/// Progress for the ring: measured bytes when known, otherwise a gentle time estimate that
	/// never claims to be finished before the installer says so.
	fn progress(&mut self) -> (f32, Option<f32>) {
		let shared = self.shared.lock().unwrap();
		if matches!(shared.outcome, Some(Ok(()))) {
			return (1.0, shared.measured.map(|_| 1.0));
		}
		let estimate = 1.0 - (-self.started.elapsed().as_secs_f32() / 3.5).exp();
		let fraction = shared.measured.unwrap_or(0.0).max(estimate * 0.9).min(0.96);
		(fraction, shared.measured)
	}
}

/// A preview build (no payload) walks through the screens without touching the PC.
fn preview(watch: &Watch) {
	for step in 1..=35 {
		std::thread::sleep(Duration::from_millis(100));
		watch.shared.lock().unwrap().measured = Some(step as f32 / 35.0);
		watch.ctx.request_repaint();
	}
}

impl eframe::App for Setup {
	fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
		palette(visuals.dark_mode).bg.to_normalized_gamma_f32()
	}

	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let ctx = ui.ctx().clone();
		let colors = palette(ctx.theme() == egui::Theme::Dark);
		let full = ui.max_rect();
		ui.painter().rect_filled(full, 0.0, colors.bg);

		// Never close half-way through an install.
		if self.page == Page::Installing && ctx.input(|input| input.viewport().close_requested()) {
			ctx.send_viewport_cmd(ViewportCommand::CancelClose);
		}

		let (progress, measured) = if self.page == Page::Installing {
			self.progress()
		} else {
			(0.0, None)
		};
		let shown = ctx.animate_value_with_time(ui.scope_id().with("ring"), progress, 0.3);
		if self.page == Page::Installing {
			let outcome = self.shared.lock().unwrap().outcome.clone();
			match outcome {
				Some(Ok(())) if shown >= 0.995 => self.go(Page::Done),
				Some(Err(message)) => self.go(Page::Failed(message)),
				_ => ctx.request_repaint(),
			}
		}
		let since = self.page_since.elapsed().as_secs_f32();
		if since < 0.6 {
			ctx.request_repaint();
		}

		// Icon, with the install ring or the done badge.
		let cx = full.center().x;
		let icon_rect =
			Rect::from_center_size(pos2(cx, full.top() + 132.0), vec2(ICON_SIZE, ICON_SIZE));
		let tile = icon_rect.shrink(ICON_SIZE * 0.1);
		let shadow = egui::Shadow {
			offset: [0, 10],
			blur: 28,
			spread: 0,
			color: Color32::from_black_alpha(if colors.bg.r() < 128 { 110 } else { 50 }),
		};
		ui.painter().add(shadow.as_shape(tile, 24));
		let dimmed = self.page == Page::Installing;
		let tint = if dimmed {
			Color32::from_white_alpha(140)
		} else {
			Color32::WHITE
		};
		ui.painter().image(
			self.icon.id(),
			icon_rect,
			Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
			tint,
		);
		if dimmed {
			ring(
				ui.painter(),
				icon_rect.center(),
				ICON_SIZE * 0.5 + 12.0,
				shown,
				&colors,
			);
		}
		if self.page == Page::Done {
			let pop = ease_out_back((since / 0.4).min(1.0));
			badge(ui.painter(), tile.max - vec2(2.0, 2.0), pop, &colors);
		}

		// Everything below the icon fades and lifts in when the page changes.
		let fade = (since / 0.2).min(1.0);
		let mut painter = ui.painter().clone();
		painter.multiply_opacity(fade);
		let lift = (1.0 - fade) * 6.0;
		let title_y = icon_rect.bottom() + 26.0 + lift;
		let button =
			Rect::from_center_size(pos2(cx, full.bottom() - 92.0 + lift), vec2(220.0, 38.0));
		let below = pos2(cx, button.bottom() + 20.0);

		let page = self.page.clone();
		match page {
			Page::Welcome => self.welcome(ui, &painter, &colors, title_y, button, below),
			Page::Installing => {
				title(&painter, cx, title_y, "Installing…", &colors);
				let status = match measured {
					Some(fraction) => {
						format!("{}%  ·  Copying files", (fraction * 100.0).round() as u32)
					}
					None => "Copying files".to_owned(),
				};
				subtitle(&painter, cx, title_y + 32.0, &status, &colors);
				painter.text(
					pos2(cx, full.bottom() - 48.0),
					Align2::CENTER_CENTER,
					"This takes a few seconds.",
					FontId::proportional(12.0),
					colors.ink2,
				);
			}
			Page::Done => {
				title(&painter, cx, title_y, "Melon Discord is ready", &colors);
				paragraph(
					&painter,
					pos2(cx, title_y + 36.0),
					"Sign in with your Discord account. Your chats and settings stay on this PC.",
					&colors,
				);
				if primary(ui, &painter, button, "Open Melon Discord", &colors) || enter(&ctx) {
					self.open_app(&ctx);
				}
				if secondary(ui, &painter, below, "Close", &colors) || escape(&ctx) {
					ctx.send_viewport_cmd(ViewportCommand::Close);
				}
			}
			Page::Failed(message) => {
				title(&painter, cx, title_y, "Couldn't install", &colors);
				paragraph(&painter, pos2(cx, title_y + 36.0), &message, &colors);
				if primary(ui, &painter, button, "Try Again", &colors) || enter(&ctx) {
					self.install(&ctx);
				}
				if secondary(ui, &painter, below, "Close", &colors) || escape(&ctx) {
					ctx.send_viewport_cmd(ViewportCommand::Close);
				}
			}
		}
	}
}

impl Setup {
	fn welcome(
		&mut self,
		ui: &mut egui::Ui,
		painter: &Painter,
		colors: &Palette,
		title_y: f32,
		button: Rect,
		below: Pos2,
	) {
		let ctx = ui.ctx().clone();
		let cx = button.center().x;
		let installed = self
			.installed
			.as_ref()
			.map(|installed| installed.version.clone());
		let (heading, detail, action) = match installed.as_deref() {
			None => (
				"Melon Discord".to_owned(),
				format!("Version {VERSION}"),
				"Install",
			),
			Some(version) if version == VERSION => (
				"Melon Discord is installed".to_owned(),
				format!("Version {VERSION}"),
				"Reinstall",
			),
			Some(version) => (
				"Update Melon Discord".to_owned(),
				format!("{version} → {VERSION}"),
				"Update",
			),
		};
		title(painter, cx, title_y, &heading, colors);
		subtitle(painter, cx, title_y + 32.0, &detail, colors);

		if installed.is_none() {
			let card = Rect::from_center_size(pos2(cx, title_y + 108.0), vec2(300.0, 80.0));
			painter.rect_filled(card, 10.0, colors.raised);
			painter.rect_stroke(
				card,
				10.0,
				Stroke::new(1.0, colors.line),
				StrokeKind::Inside,
			);
			let (top, bottom) = card.split_top_bottom_at_y(card.center().y);
			painter.line_segment(
				[
					pos2(top.left() + 12.0, top.bottom()),
					pos2(top.right() - 12.0, top.bottom()),
				],
				Stroke::new(1.0, colors.line),
			);
			toggle(
				ui,
				painter,
				top,
				"Desktop shortcut",
				&mut self.desktop,
				colors,
			);
			toggle(
				ui,
				painter,
				bottom,
				"Open when Windows starts",
				&mut self.startup,
				colors,
			);
			let footer = if PAYLOAD.is_empty() {
				"Preview build · nothing will be installed"
			} else {
				"Installs for your account only · No admin needed"
			};
			painter.text(
				below,
				Align2::CENTER_CENTER,
				footer,
				FontId::proportional(11.5),
				colors.ink2,
			);
		} else {
			paragraph(
				painter,
				pos2(cx, title_y + 64.0),
				"Your chats, settings and sign-in are kept.",
				colors,
			);
			if secondary(ui, painter, below, "Uninstall…", colors) {
				self.uninstall(&ctx);
			}
		}
		if primary(ui, painter, button, action, colors) || enter(&ctx) {
			self.install(&ctx);
		}
		if escape(&ctx) {
			ctx.send_viewport_cmd(ViewportCommand::Close);
		}
	}
}

// ---------------------------------------------------------------------------------------------
// Drawing helpers

fn enter(ctx: &egui::Context) -> bool {
	ctx.memory(|memory| memory.focused().is_none())
		&& ctx.input(|input| input.key_pressed(Key::Enter))
}

fn escape(ctx: &egui::Context) -> bool {
	ctx.input(|input| input.key_pressed(Key::Escape))
}

fn title(painter: &Painter, cx: f32, y: f32, text: &str, colors: &Palette) {
	painter.text(
		pos2(cx, y),
		Align2::CENTER_TOP,
		text,
		semibold(22.0),
		colors.ink,
	);
}

fn subtitle(painter: &Painter, cx: f32, y: f32, text: &str, colors: &Palette) {
	painter.text(
		pos2(cx, y),
		Align2::CENTER_TOP,
		text,
		FontId::proportional(13.0),
		colors.ink2,
	);
}

fn paragraph(painter: &Painter, top: Pos2, text: &str, colors: &Palette) {
	let mut job = egui::text::LayoutJob::simple(
		text.to_owned(),
		FontId::proportional(13.5),
		colors.ink2,
		300.0,
	);
	job.halign = egui::Align::Center;
	let galley = painter.layout_job(job);
	painter.galley(top, galley, colors.ink2);
}

fn focus_ring(
	painter: &Painter,
	rect: Rect,
	radius: f32,
	response: &egui::Response,
	colors: &Palette,
) {
	if response.has_focus() {
		painter.rect_stroke(
			rect.expand(3.0),
			radius + 3.0,
			Stroke::new(2.0, colors.accent),
			StrokeKind::Outside,
		);
	}
}

fn primary(
	ui: &mut egui::Ui,
	painter: &Painter,
	rect: Rect,
	label: &str,
	colors: &Palette,
) -> bool {
	let response = ui
		.interact(rect, ui.scope_id().with(("primary", label)), Sense::click())
		.on_hover_cursor(CursorIcon::PointingHand);
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
	let fill = if response.is_pointer_button_down_on() {
		mix(colors.accent, colors.bg, 0.18)
	} else if response.hovered() {
		mix(colors.accent, colors.ink, 0.12)
	} else {
		colors.accent
	};
	painter.rect_filled(rect, 9.0, fill);
	focus_ring(painter, rect, 9.0, &response, colors);
	painter.text(
		rect.center(),
		Align2::CENTER_CENTER,
		label,
		semibold(14.0),
		colors.on_accent,
	);
	response.clicked()
}

fn secondary(
	ui: &mut egui::Ui,
	painter: &Painter,
	center: Pos2,
	label: &str,
	colors: &Palette,
) -> bool {
	let font = FontId::proportional(13.0);
	let width = painter
		.layout_no_wrap(label.to_owned(), font.clone(), colors.ink2)
		.size()
		.x;
	let rect = Rect::from_center_size(center, vec2(width + 16.0, 26.0));
	let response = ui
		.interact(
			rect,
			ui.scope_id().with(("secondary", label)),
			Sense::click(),
		)
		.on_hover_cursor(CursorIcon::PointingHand);
	response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
	let color = if response.hovered() {
		colors.ink
	} else {
		colors.ink2
	};
	painter.text(center, Align2::CENTER_CENTER, label, font, color);
	focus_ring(painter, rect, 6.0, &response, colors);
	response.clicked()
}

fn toggle(
	ui: &mut egui::Ui,
	painter: &Painter,
	row: Rect,
	label: &str,
	on: &mut bool,
	colors: &Palette,
) {
	let response = ui
		.interact(row, ui.scope_id().with(("toggle", label)), Sense::click())
		.on_hover_cursor(CursorIcon::PointingHand);
	if response.clicked() {
		*on = !*on;
	}
	response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, label));
	painter.text(
		pos2(row.left() + 14.0, row.center().y),
		Align2::LEFT_CENTER,
		label,
		FontId::proportional(13.5),
		colors.ink,
	);
	let t = ui.ctx().animate_bool_with_time(response.id, *on, 0.15);
	let track = Rect::from_center_size(pos2(row.right() - 32.0, row.center().y), vec2(36.0, 20.0));
	painter.rect_filled(track, 10.0, mix(colors.line, colors.accent, t));
	let knob_x = egui::lerp(track.left() + 10.0..=track.right() - 10.0, t);
	painter.circle_filled(
		pos2(knob_x, track.center().y),
		7.5,
		mix(colors.ink2, colors.on_accent, t),
	);
	focus_ring(painter, track, 10.0, &response, colors);
}

/// The install ring: a thin track with the progress arc on top, starting at twelve o'clock.
fn ring(painter: &Painter, center: Pos2, radius: f32, fraction: f32, colors: &Palette) {
	painter.circle_stroke(center, radius, Stroke::new(4.0, colors.track));
	if fraction <= 0.0 {
		return;
	}
	let steps = ((96.0 * fraction).ceil() as usize).max(2);
	let points: Vec<Pos2> = (0..=steps)
		.map(|step| {
			let angle = -std::f32::consts::FRAC_PI_2
				+ std::f32::consts::TAU * fraction * step as f32 / steps as f32;
			center + radius * vec2(angle.cos(), angle.sin())
		})
		.collect();
	// Round caps at both ends.
	painter.circle_filled(points[0], 2.0, colors.accent);
	painter.circle_filled(points[steps], 2.0, colors.accent);
	painter.add(Shape::line(points, Stroke::new(4.0, colors.accent)));
}

/// The check badge that pops onto the icon's corner when the install finishes.
fn badge(painter: &Painter, center: Pos2, scale: f32, colors: &Palette) {
	if scale <= 0.0 {
		return;
	}
	painter.circle_filled(center, 20.0 * scale, colors.bg);
	painter.circle_filled(center, 17.0 * scale, colors.accent);
	let check = [vec2(-6.5, 0.5), vec2(-2.0, 5.0), vec2(6.5, -4.5)]
		.map(|point| center + point * scale)
		.to_vec();
	painter.add(Shape::line(
		check,
		Stroke::new(2.6 * scale, colors.on_accent),
	));
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reads_registry_values_by_exact_name() {
		let output = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Melon Discord\r\n    DisplayVersionX    REG_SZ    9.9.9\r\n    DisplayVersion    REG_SZ    0.9.3\r\n\r\n";
		assert_eq!(
			parse_registry(output, "DisplayVersion").as_deref(),
			Some("0.9.3")
		);
		let path = "    InstallLocation    REG_SZ    C:\\Users\\a b\\AppData\\Local\\Programs\\Melon Discord\r\n";
		assert_eq!(
			parse_registry(path, "InstallLocation").as_deref(),
			Some("C:\\Users\\a b\\AppData\\Local\\Programs\\Melon Discord")
		);
		assert_eq!(
			parse_registry(
				"    DisplayVersion    REG_DWORD    0x1\r\n",
				"DisplayVersion"
			),
			None
		);
		assert_eq!(parse_registry("", "DisplayVersion"), None);
	}

	#[test]
	fn exit_codes_map_to_outcomes() {
		assert!(outcome(Some(0)).is_ok());
		assert_eq!(outcome(Some(2)).unwrap_err().code, 2);
		assert_eq!(outcome(None).unwrap_err().code, 1);
	}
}
