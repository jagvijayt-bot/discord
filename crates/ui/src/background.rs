//! App background image: one picture behind the interface, either the cover of an installed
//! theme or the owner's own PNG/JPEG.
//!
//! The window layer paints after [`crate::design::paint_backdrop`] and before any panel, so the
//! image sits under every Liquid Glass surface the way the aurora does. The owner's picture takes
//! the window-image slot from the active theme, and a live theme preview takes it from both, so
//! two pictures never stack. Loading never blocks a frame: the desktop decodes off the UI thread
//! and hands the pixels here, and a missing or unreadable file paints nothing instead of leaving
//! a hole in the backdrop.
use std::{
	cell::{Cell, RefCell},
	path::{Path, PathBuf},
	sync::Arc,
};

/// Largest file the owner may choose, matching the local image picker's own bound.
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// Where the background picture comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
	/// The plain backdrop; no picture is drawn.
	#[default]
	None,
	/// The card cover of an installed theme, by theme id.
	ThemeCover { theme: String },
	/// The owner's own PNG or JPEG.
	CustomImage { path: PathBuf },
	/// One of the wallpapers shipped with Melon, by its bundled name.
	Bundled { name: String },
}

/// Wallpapers shipped with the app: bundled name, display-name key, and PNG bytes.
pub const BUNDLED: &[(&str, &str, &[u8])] = &[
	(
		"aurora-dusk",
		"background-name-aurora-dusk",
		include_bytes!("../assets/backgrounds/aurora-dusk.png"),
	),
	(
		"ocean-mist",
		"background-name-ocean-mist",
		include_bytes!("../assets/backgrounds/ocean-mist.png"),
	),
	(
		"ember-fog",
		"background-name-ember-fog",
		include_bytes!("../assets/backgrounds/ember-fog.png"),
	),
	(
		"pastel-mesh",
		"background-name-pastel-mesh",
		include_bytes!("../assets/backgrounds/pastel-mesh.png"),
	),
	(
		"mountain-dusk",
		"background-name-mountain-dusk",
		include_bytes!("../assets/backgrounds/mountain-dusk.png"),
	),
	(
		"nebula-night",
		"background-name-nebula-night",
		include_bytes!("../assets/backgrounds/nebula-night.png"),
	),
];

impl Source {
	/// Whether any picture is asked for, whether or not its pixels are loaded yet.
	pub fn is_some(&self) -> bool {
		!matches!(self, Self::None)
	}
}

/// How the image fills the area it was given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
	/// Fill the area, cropping the overflow.
	#[default]
	Cover,
	/// Show the whole image, leaving the backdrop around it.
	Contain,
}

impl Fit {
	pub const ALL: [Self; 2] = [Self::Cover, Self::Contain];

	pub fn key(self) -> &'static str {
		match self {
			Self::Cover => "settings-background-fit-cover",
			Self::Contain => "settings-background-fit-contain",
		}
	}
}

/// What the image is drawn behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Area {
	/// The whole window, under the rail and every panel.
	#[default]
	FullWindow,
	/// Only the conversation, the way a theme's message-list image works.
	ChatOnly,
}

impl Area {
	pub const ALL: [Self; 2] = [Self::FullWindow, Self::ChatOnly];

	pub fn key(self) -> &'static str {
		match self {
			Self::FullWindow => "settings-background-area-full-window",
			Self::ChatOnly => "settings-background-area-chat-only",
		}
	}
}

/// The chosen background: its picture, opacity and how it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct BackgroundStyle {
	pub source: Source,
	/// `0.0..=1.0`; assignments are clamped by [`set_style`].
	pub opacity: f32,
	pub fit: Fit,
	pub area: Area,
}

impl Default for BackgroundStyle {
	fn default() -> Self {
		Self {
			source: Source::None,
			opacity: 0.35,
			fit: Fit::Cover,
			area: Area::FullWindow,
		}
	}
}

impl BackgroundStyle {
	/// Opacity clamped to the range the slider and the saved preference both allow.
	pub fn opacity(&self) -> f32 {
		if self.opacity.is_finite() {
			self.opacity.clamp(0.0, 1.0)
		} else {
			Self::default().opacity
		}
	}
}

thread_local! {
	static STYLE: RefCell<BackgroundStyle> = RefCell::new(BackgroundStyle::default());
	/// Pixels for the current source, tagged with the source they belong to. A tag that no
	/// longer matches the style is stale (the theme or file changed) and is never painted.
	static IMAGE: RefCell<Option<(Source, Arc<egui::ColorImage>)>> = const { RefCell::new(None) };
	static TEXTURE: RefCell<Option<(Arc<egui::ColorImage>, egui::TextureHandle)>> = const { RefCell::new(None) };
	/// The custom file the desktop is decoding right now, so one frame starts one load.
	static LOADING: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
	/// Decoded bundled wallpapers, keyed by name, for the settings gallery's thumbnails.
	static PREVIEWS: RefCell<std::collections::HashMap<String, Arc<egui::ColorImage>>> =
		RefCell::new(std::collections::HashMap::new());
	/// The custom file that failed, with the reason. It is not retried until the owner picks
	/// the path again, so a deleted file cannot drive a decode every frame.
	static FAILED: RefCell<Option<(PathBuf, String)>> = const { RefCell::new(None) };
	static PICK_REQUESTED: Cell<bool> = const { Cell::new(false) };
	/// Another layer (a live theme preview) already paints the window image, so this one does
	/// not stack a second picture under it.
	static WINDOW_IMAGE_CLAIMED: Cell<bool> = const { Cell::new(false) };
}

/// The current background choices.
pub fn style() -> BackgroundStyle {
	STYLE.with(|style| style.borrow().clone())
}

/// Replace the choices. Changing the source drops pixels and load state that belong to the
/// previous one, so a cover is never painted for the file that replaced it.
pub fn set_style(mut style: BackgroundStyle) {
	let opacity = style.opacity();
	style.opacity = opacity;
	STYLE.with(|current| {
		let mut current = current.borrow_mut();
		if current.source == style.source {
			*current = style;
			return;
		}
		*current = style;
		IMAGE.with(|image| *image.borrow_mut() = None);
		TEXTURE.with(|texture| *texture.borrow_mut() = None);
		LOADING.with(|loading| *loading.borrow_mut() = None);
		FAILED.with(|failed| *failed.borrow_mut() = None);
	});
}

/// Start drawing an installed theme's cover, with the pixels the card already decoded.
pub fn use_theme_cover(theme: &str, image: Option<Arc<egui::ColorImage>>) {
	let mut next = style();
	next.source = Source::ThemeCover {
		theme: theme.to_owned(),
	};
	set_style(next);
	let Some(image) = image else {
		return;
	};
	let style = style();
	IMAGE.with(|stored| *stored.borrow_mut() = Some((style.source, image)));
}

/// Start drawing the owner's own file; its pixels arrive through [`finish_load`].
pub fn use_custom_image(path: impl Into<PathBuf>) {
	let path = path.into();
	// Choosing the same path again retries it: the file may have been fixed or restored.
	FAILED.with(|failed| {
		let mut failed = failed.borrow_mut();
		if failed.as_ref().is_some_and(|(failed, _)| *failed == path) {
			*failed = None;
		}
	});
	let mut style = style();
	style.source = Source::CustomImage { path };
	set_style(style);
}

/// Decode one bundled wallpaper into pixels, cached so the settings gallery and the background
/// itself decode each picture at most once per run.
pub fn bundled_preview(name: &str) -> Option<Arc<egui::ColorImage>> {
	let (_, _, bytes) = BUNDLED.iter().find(|(bundled, _, _)| *bundled == name)?;
	PREVIEWS.with(|previews| {
		let mut previews = previews.borrow_mut();
		if let Some(cached) = previews.get(name) {
			return Some(cached.clone());
		}
		let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
			.ok()?
			.to_rgba8();
		let size = [image.width() as usize, image.height() as usize];
		let pixels = image.into_raw();
		let decoded = Arc::new(egui::ColorImage::from_rgba_unmultiplied(size, &pixels));
		previews.insert(name.to_owned(), decoded.clone());
		Some(decoded)
	})
}

/// Start drawing one of the bundled wallpapers; an unknown name keeps the current background.
pub fn use_bundled(name: &str) {
	if BUNDLED.iter().all(|(bundled, _, _)| *bundled != name) {
		return;
	}
	let mut next = style();
	next.source = Source::Bundled {
		name: name.to_owned(),
	};
	set_style(next);
	let chosen = style();
	if IMAGE.with(|stored| {
		stored
			.borrow()
			.as_ref()
			.is_some_and(|(source, _)| *source == chosen.source)
	}) {
		return;
	}
	if let Some(image) = bundled_preview(name) {
		IMAGE.with(|stored| *stored.borrow_mut() = Some((chosen.source, image)));
	}
}

/// Back to the plain backdrop.
pub fn clear() {
	let mut style = style();
	style.source = Source::None;
	set_style(style);
}

/// The cover pixels `apply_theme` resolved for the chosen theme, or `None` when the theme is
/// uninstalled, broken or has no cover. Called on every theme change; an unchanged image keeps
/// its texture.
pub fn receive_cover(image: Option<Arc<egui::ColorImage>>) {
	let style = style();
	if !matches!(style.source, Source::ThemeCover { .. }) {
		return;
	}
	match image {
		Some(image) => {
			let unchanged = IMAGE.with(|stored| {
				stored.borrow().as_ref().is_some_and(|(source, old)| {
					*source == style.source && Arc::ptr_eq(old, &image)
				})
			});
			if !unchanged {
				IMAGE.with(|stored| *stored.borrow_mut() = Some((style.source.clone(), image)));
			}
		}
		// A theme that lost its cover falls back to the backdrop instead of a stale picture.
		None => IMAGE.with(|stored| {
			let mut stored = stored.borrow_mut();
			if stored
				.as_ref()
				.is_some_and(|(source, _)| *source == style.source)
			{
				*stored = None;
			}
		}),
	}
}

/// Whether another layer already paints a window image (a live theme preview), which takes the
/// background slot so two pictures never stack.
pub fn set_window_image_claimed(claimed: bool) {
	WINDOW_IMAGE_CLAIMED.set(claimed);
}

/// Ask for the native image picker; the desktop opens it on its next pass.
pub fn request_pick() {
	PICK_REQUESTED.set(true);
}

/// Take the picker request, at most once per click.
pub fn take_pick_request() -> bool {
	PICK_REQUESTED.replace(false)
}

/// The custom file waiting to be decoded, if any. Bounded to one per change of path or failure.
pub fn pending_load() -> Option<PathBuf> {
	let style = style();
	let Source::CustomImage { path } = &style.source else {
		return None;
	};
	if path.as_os_str().is_empty() {
		return None;
	}
	if IMAGE.with(|stored| {
		stored
			.borrow()
			.as_ref()
			.is_some_and(|(source, _)| *source == style.source)
	}) {
		return None;
	}
	if LOADING.with(|loading| loading.borrow().as_deref() == Some(path.as_path())) {
		return None;
	}
	if FAILED.with(|failed| {
		failed
			.borrow()
			.as_ref()
			.is_some_and(|(failed, _)| failed == path)
	}) {
		return None;
	}
	Some(path.clone())
}

/// Mark a path as being decoded, so the next frames do not start a second worker.
pub fn load_started(path: &Path) {
	LOADING.with(|loading| *loading.borrow_mut() = Some(path.to_owned()));
}

/// Accept a finished decode. A result for a path the owner has since replaced is dropped.
pub fn finish_load(path: &Path, result: Result<Arc<egui::ColorImage>, String>) {
	let style = style();
	if LOADING.with(|loading| loading.borrow().as_deref() == Some(path)) {
		LOADING.with(|loading| *loading.borrow_mut() = None);
	}
	if style.source
		!= (Source::CustomImage {
			path: path.to_owned(),
		}) {
		return;
	}
	match result {
		Ok(image) => {
			FAILED.with(|failed| *failed.borrow_mut() = None);
			IMAGE.with(|stored| *stored.borrow_mut() = Some((style.source.clone(), image)));
			TEXTURE.with(|texture| *texture.borrow_mut() = None);
		}
		Err(error) => FAILED.with(|failed| {
			*failed.borrow_mut() = Some((path.to_owned(), error));
		}),
	}
}

/// Why the chosen custom file could not be loaded, for the settings page.
pub fn load_error() -> Option<String> {
	let style = style();
	let Source::CustomImage { path } = &style.source else {
		return None;
	};
	FAILED.with(|failed| {
		failed
			.borrow()
			.as_ref()
			.filter(|(failed, _)| failed == path)
			.map(|(_, error)| error.clone())
	})
}

/// Alpha an opacity setting paints with: the same 0-255 scale message surfaces use.
pub fn alpha(opacity: f32) -> u8 {
	(opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The image rectangle for `area`: `Cover` fills and crops, `Contain` fits inside. `None` when
/// either side is empty, which is what a missing decode looks like.
pub fn fit_rect(area: egui::Rect, image: egui::Vec2, fit: Fit) -> Option<egui::Rect> {
	if area.width() <= 0.0 || area.height() <= 0.0 || image.x <= 0.0 || image.y <= 0.0 {
		return None;
	}
	let ratio = area.size() / image;
	let scale = match fit {
		Fit::Cover => ratio.x.max(ratio.y),
		Fit::Contain => ratio.x.min(ratio.y),
	};
	Some(egui::Rect::from_center_size(area.center(), image * scale))
}

fn texture(ctx: &egui::Context, source: &Source) -> Option<egui::TextureHandle> {
	let image = IMAGE.with(|stored| {
		stored
			.borrow()
			.as_ref()
			.filter(|(tag, _)| tag == source)
			.map(|(_, image)| image.clone())
	})?;
	// A picture wider than the driver allows would fail to upload; the backdrop shows instead.
	if image
		.resolution()
		.iter()
		.any(|side| *side > ctx.input(|input| input.max_texture_side))
	{
		return None;
	}
	TEXTURE.with(|texture| {
		let mut texture = texture.borrow_mut();
		if let Some((cached, handle)) = texture.as_ref()
			&& Arc::ptr_eq(cached, &image)
		{
			return Some(handle.clone());
		}
		let handle = ctx.load_texture(
			"app-background",
			image.clone(),
			egui::TextureOptions::LINEAR,
		);
		*texture = Some((image, handle.clone()));
		Some(handle)
	})
}

fn paint_rect(
	painter: &egui::Painter,
	ctx: &egui::Context,
	rect: egui::Rect,
	style: &BackgroundStyle,
) {
	if rect.width() <= 0.0 || rect.height() <= 0.0 || !style.source.is_some() {
		return;
	}
	let Some(texture) = texture(ctx, &style.source) else {
		return;
	};
	let Some(image_rect) = fit_rect(rect, texture.resolution_vec2(), style.fit) else {
		return;
	};
	painter
		.with_clip_rect(rect.intersect(painter.clip_rect()))
		.image(
			texture.id(),
			image_rect,
			egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
			egui::Color32::from_white_alpha(alpha(style.opacity)),
		);
}

/// Paint a full-window background under every panel. Called right after the backdrop, before
/// the rail and sidebars are drawn.
pub fn paint(ctx: &egui::Context) {
	let style = style();
	if style.area != Area::FullWindow {
		return;
	}
	if WINDOW_IMAGE_CLAIMED.get() {
		return;
	}
	let painter = ctx.layer_painter(egui::LayerId::background());
	paint_rect(&painter, ctx, ctx.content_rect(), &style);
}

/// Paint a conversation-only background behind the message list, where the theme's own
/// message-list image would go.
pub fn paint_chat(ui: &egui::Ui, rect: egui::Rect) {
	let style = style();
	if style.area != Area::ChatOnly {
		return;
	}
	if WINDOW_IMAGE_CLAIMED.get() {
		return;
	}
	paint_rect(ui.painter(), ui.ctx(), rect, &style);
}

#[cfg(test)]
mod tests {
	use super::*;

	fn area(width: f32, height: f32) -> egui::Rect {
		egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height))
	}

	#[test]
	fn cover_fills_the_area_and_crops_the_overflow() {
		let area = area(1000.0, 500.0);
		let fitted = fit_rect(area, egui::vec2(400.0, 400.0), Fit::Cover).unwrap();
		assert_eq!(fitted.size(), egui::vec2(1000.0, 1000.0));
		assert_eq!(fitted.center(), area.center());
		// Every corner of the area is covered, so nothing of the backdrop shows through.
		assert!(fitted.contains(area.left_top()) && fitted.contains(area.right_bottom()));
	}

	#[test]
	fn contain_fits_inside_a_wide_or_tall_area() {
		let wide = fit_rect(area(1000.0, 500.0), egui::vec2(400.0, 400.0), Fit::Contain).unwrap();
		assert_eq!(wide.size(), egui::vec2(500.0, 500.0));
		assert_eq!(wide.center(), egui::pos2(500.0, 250.0));
		let tall = fit_rect(area(200.0, 800.0), egui::vec2(100.0, 400.0), Fit::Contain).unwrap();
		assert_eq!(tall.size(), egui::vec2(200.0, 800.0));
	}

	#[test]
	fn an_empty_area_or_image_paints_nothing() {
		assert!(fit_rect(area(0.0, 100.0), egui::vec2(10.0, 10.0), Fit::Cover).is_none());
		assert!(fit_rect(area(100.0, 100.0), egui::vec2(0.0, 10.0), Fit::Cover).is_none());
		// A broken preference must not reach the painter with a negative opacity.
		assert_eq!(alpha(2.0), 255);
		assert_eq!(alpha(-1.0), 0);
		assert_eq!(alpha(0.5), 128);
	}

	#[test]
	fn opacity_and_fit_survive_a_round_trip() {
		let style = BackgroundStyle {
			source: Source::CustomImage {
				path: PathBuf::from("/tmp/example.png"),
			},
			opacity: 4.0,
			fit: Fit::Contain,
			area: Area::ChatOnly,
		};
		set_style(style);
		let stored = super::style();
		assert_eq!(stored.opacity, 1.0);
		assert_eq!(stored.fit, Fit::Contain);
		assert_eq!(stored.area, Area::ChatOnly);
		assert_eq!(
			stored.source,
			Source::CustomImage {
				path: PathBuf::from("/tmp/example.png")
			}
		);
		// A missing file is never painted and never retried on its own.
		finish_load(Path::new("/tmp/example.png"), Err("gone".into()));
		assert_eq!(load_error().as_deref(), Some("gone"));
		assert_eq!(pending_load(), None);
		clear();
		assert_eq!(super::style().source, Source::None);
		assert_eq!(load_error(), None);
	}
}
