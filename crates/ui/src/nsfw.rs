//! BlurNSFW built-in plugin: media in age-restricted channels is shown pixelated and dimmed
//! until the pointer reveals it or a click reveals it for this session.
use crate::{built_in_plugins, design};
use egui::{Color32, Context, Mesh, Rect, Sense, TextureId};
use model::{EmbedMedia, Id};
use std::collections::HashSet;

/// Pixelated previews smaller than this are icons, not media, and stay legible.
const MIN_CONCEALED_EDGE: f32 = 72.0;
/// Most attachments revealed in one session; a stale set is cleared rather than grown.
const MAX_REVEALED: usize = 4096;

const ACTIVE_KEY: &str = "blur-nsfw-active";
const REVEAL_ON_HOVER_KEY: &str = "blur-nsfw-reveal-on-hover";
const REVEALED_KEY: &str = "blur-nsfw-revealed";

/// Per-session choices for the built-in BlurNSFW plugin. The reveal set itself is session-only
/// by design and lives in egui's temporary data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
	/// Reveal age-restricted media while the pointer is over it. When off, only a click reveals.
	pub reveal_on_hover: bool,
}

impl Default for Settings {
	fn default() -> Self {
		Self {
			reveal_on_hover: true,
		}
	}
}

/// Publishes the plugin setting for this frame; media helpers read it without needing the UI.
pub(crate) fn publish(ctx: &Context, settings: Settings) {
	ctx.data_mut(|data| {
		data.insert_temp(
			egui::Id::unique(REVEAL_ON_HOVER_KEY),
			settings.reveal_on_hover,
		);
	});
}

fn reveal_on_hover(ctx: &Context) -> bool {
	ctx.data(|data| {
		data.get_temp::<bool>(egui::Id::unique(REVEAL_ON_HOVER_KEY))
			.unwrap_or(true)
	})
}

/// Marks media drawn inside this scope as age-restricted, restoring the previous value on drop.
pub(crate) struct Active {
	ctx: Context,
	previous: Option<bool>,
}

impl Drop for Active {
	fn drop(&mut self) {
		let previous = self.previous;
		self.ctx.data_mut(|data| match previous {
			Some(previous) => {
				data.insert_temp(egui::Id::unique(ACTIVE_KEY), previous);
			}
			None => {
				data.remove_temp::<bool>(egui::Id::unique(ACTIVE_KEY));
			}
		});
	}
}

/// Scope a message's media with the channel's age restriction.
pub(crate) fn scope(ctx: &Context, nsfw: bool) -> Active {
	let previous = ctx.data(|data| data.get_temp::<bool>(egui::Id::unique(ACTIVE_KEY)));
	ctx.data_mut(|data| data.insert_temp(egui::Id::unique(ACTIVE_KEY), nsfw));
	Active {
		ctx: ctx.clone(),
		previous,
	}
}

/// Whether the plugin currently conceals media in the scope being drawn.
pub(crate) fn active(ctx: &Context) -> bool {
	built_in_plugins::on(ctx, built_in_plugins::BLUR_NSFW)
		&& ctx
			.data(|data| data.get_temp::<bool>(egui::Id::unique(ACTIVE_KEY)))
			.unwrap_or(false)
}

/// Stable per-session key for one attachment.
pub(crate) fn attachment_key(id: Id) -> u64 {
	hash(0x61, &id.0.to_le_bytes())
}

/// Stable per-session key for one sticker.
pub(crate) fn sticker_key(id: Id) -> u64 {
	hash(0x73, &id.0.to_le_bytes())
}

/// Stable per-session key for an embed image, which has no attachment id.
pub(crate) fn media_key(media: &EmbedMedia) -> u64 {
	let mut key = hash(0x6d, &[]);
	if let Some(url) = media.url.as_deref().or(media.proxy_url.as_deref()) {
		key = hash(key, url.as_bytes());
	}
	if media.url.is_none() && media.proxy_url.is_none() {
		key = hash(key, &media.width.to_le_bytes());
		key = hash(key, &media.height.to_le_bytes());
	}
	key
}

pub(crate) fn revealed(ctx: &Context, key: u64) -> bool {
	ctx.data(|data| {
		data.get_temp::<HashSet<u64>>(egui::Id::unique(REVEALED_KEY))
			.is_some_and(|revealed| revealed.contains(&key))
	})
}

/// Reveal one attachment for the rest of the session.
pub(crate) fn reveal(ctx: &Context, key: u64) {
	ctx.data_mut(|data| {
		let revealed = data.get_temp_mut_or_default::<HashSet<u64>>(egui::Id::unique(REVEALED_KEY));
		if revealed.len() >= MAX_REVEALED {
			revealed.clear();
		}
		revealed.insert(key);
	});
	ctx.request_repaint();
}

/// Paints the pixelated cover over `rect` when the media is not revealed. `texture` is the
/// already-decoded picture, sampled once per block so no second decode or download is needed.
/// Returns whether the media stayed concealed, so callers can turn a click into a reveal
/// instead of opening the original.
pub(crate) fn cover(ui: &egui::Ui, key: u64, rect: Rect, texture: Option<TextureId>) -> bool {
	let ctx = ui.ctx();
	if !active(ctx) || revealed(ctx, key) || rect.width().max(rect.height()) < MIN_CONCEALED_EDGE {
		return false;
	}
	if reveal_on_hover(ctx) && ui.rect_contains_pointer(rect) {
		return false;
	}
	let painter = ui.painter().with_clip_rect(rect);
	let colors = design::palette(ui);
	match texture {
		Some(texture) if rect.width() > 1.0 && rect.height() > 1.0 => {
			let columns = ((rect.width() / 18.0).round() as usize).clamp(6, 40);
			let rows =
				((rect.height() / rect.width() * columns as f32).round() as usize).clamp(4, 40);
			let mut mesh = Mesh {
				texture_id: texture,
				..Default::default()
			};
			for row in 0..rows {
				for column in 0..columns {
					let u = (column as f32 + 0.5) / columns as f32;
					let v = (row as f32 + 0.5) / rows as f32;
					let min = rect.min
						+ egui::vec2(
							rect.width() * column as f32 / columns as f32,
							rect.height() * row as f32 / rows as f32,
						);
					let max = rect.min
						+ egui::vec2(
							rect.width() * (column + 1) as f32 / columns as f32,
							rect.height() * (row + 1) as f32 / rows as f32,
						);
					let first = mesh.vertices.len() as u32;
					for pos in [min, egui::pos2(max.x, min.y), max, egui::pos2(min.x, max.y)] {
						mesh.vertices.push(egui::epaint::Vertex {
							pos,
							uv: egui::pos2(u, v),
							color: Color32::WHITE,
						});
					}
					mesh.add_triangle(first, first + 1, first + 2);
					mesh.add_triangle(first, first + 2, first + 3);
				}
			}
			painter.add(egui::Shape::mesh(mesh));
		}
		_ => {
			painter.rect_filled(rect, 0, colors.raised);
		}
	}
	painter.rect_filled(rect, 0, Color32::from_black_alpha(96));
	let radius = (rect.width().min(rect.height()) * 0.14).clamp(12.0, 26.0);
	painter.circle_filled(
		rect.center(),
		radius,
		Color32::from_rgba_unmultiplied(10, 10, 14, 190),
	);
	painter.circle_stroke(
		rect.center(),
		radius,
		egui::Stroke::new(1.0, Color32::from_white_alpha(45)),
	);
	paint_eye(&painter, rect.center(), radius * 1.15, Color32::WHITE);
	let id = egui::Id::unique(("blur-nsfw-cover", key, rect.min.x as i32, rect.min.y as i32));
	let response = ui
		.interact(rect, id, Sense::hover())
		.on_hover_text(crate::i18n::translate("blur-nsfw-hidden"));
	if !reveal_on_hover(ctx) {
		// Only a click can reveal it, so say the picture is clickable.
		let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
	}
	true
}

/// A simple almond eye, since the bundled icon atlas has no plain eye glyph.
fn paint_eye(painter: &egui::Painter, center: egui::Pos2, size: f32, color: Color32) {
	let half_width = size * 0.5;
	let half_height = size * 0.3;
	let steps = 12;
	let arc = |t: f32| half_height * (1.0 - t * t).max(0.0);
	let mut points = Vec::with_capacity(steps * 2 + 2);
	for index in 0..=steps {
		let t = -1.0 + 2.0 * index as f32 / steps as f32;
		points.push(center + egui::vec2(t * half_width, -arc(t)));
	}
	for index in (0..=steps).rev() {
		let t = -1.0 + 2.0 * index as f32 / steps as f32;
		points.push(center + egui::vec2(t * half_width, arc(t)));
	}
	painter.add(egui::Shape::Path(egui::epaint::PathShape {
		points,
		closed: true,
		fill: Color32::TRANSPARENT,
		stroke: egui::Stroke::new(1.6, color).into(),
	}));
	painter.circle_filled(center, half_width * 0.28, color);
}

/// FNV-1a over a stable prefix and bytes; lets keys for attachments, stickers and embed
/// images share one session set without colliding in practice.
fn hash(seed: u64, bytes: &[u8]) -> u64 {
	let mut value = 0xcbf2_9ce4_8422_2325 ^ seed;
	for byte in bytes {
		value ^= u64::from(*byte);
		value = value.wrapping_mul(0x100_0000_01b3);
	}
	value
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reveal_state_is_per_attachment_and_per_session() {
		let ctx = Context::default();
		let first = attachment_key(Id(1));
		let second = attachment_key(Id(2));
		assert_ne!(first, second);
		assert!(!revealed(&ctx, first));
		reveal(&ctx, first);
		assert!(revealed(&ctx, first));
		assert!(!revealed(&ctx, second), "another attachment stays hidden");
		let fresh = Context::default();
		assert!(!revealed(&fresh, first), "a new session forgets reveals");
	}

	#[test]
	fn embed_and_attachment_keys_do_not_cross_talk() {
		let media = EmbedMedia {
			url: Some("https://media.discordapp.net/attachments/1/2/a.png".into()),
			..Default::default()
		};
		let other = EmbedMedia {
			url: Some("https://media.discordapp.net/attachments/1/2/b.png".into()),
			..Default::default()
		};
		assert_ne!(media_key(&media), media_key(&other));
		assert_ne!(attachment_key(Id(1)), sticker_key(Id(1)));
	}
}
