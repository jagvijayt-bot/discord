use crate::design::Palette;
use crate::icons::{self, Icon};
use client_core::ChannelAccess;
use egui::emath::GuiRounding;
use egui::{Color32, Pos2, Rect, Vec2};

const DIM: f32 = 0.6;
const EYE: f32 = 22.0;
const SCROLL: f32 = 16.0;
const LOCK: f32 = 8.0;
const LOCK_GAP: f32 = 1.5;
const LOCK_U: f32 = 19.5 / 24.0;
const LOCK_V: f32 = 6.25 / 24.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Emphasis {
	Unavailable,
	Idle,
	Unread,
	Focused,
	Connected,
}

pub(crate) fn tint(colors: &Palette, access: ChannelAccess, emphasis: Emphasis) -> Color32 {
	if access.dim() {
		return colors.muted.gamma_multiply(DIM);
	}
	match emphasis {
		Emphasis::Unavailable => colors.muted.gamma_multiply(DIM),
		Emphasis::Connected => colors.accent,
		Emphasis::Focused | Emphasis::Unread => colors.text_strong,
		Emphasis::Idle => colors.muted,
	}
}

pub(crate) fn trailing(access: ChannelAccess) -> f32 {
	if access.hidden() { EYE + SCROLL } else { 0.0 }
}

pub(crate) fn paint_glyph(
	painter: &egui::Painter,
	access: ChannelAccess,
	icon: Icon,
	glyph: Rect,
	color: Color32,
) {
	if access.limited() {
		// Leave the backdrop visible around the lock instead of painting a surface over it.
		let cutout = lock_badge(glyph)
			.expand(LOCK_GAP)
			.round_to_pixels(painter.pixels_per_point());
		let clip = painter.clip_rect();
		let left = Rect::from_min_max(clip.min, Pos2::new(cutout.left(), clip.bottom()));
		let bottom = Rect::from_min_max(Pos2::new(cutout.left(), cutout.bottom()), clip.max);
		for region in [left, bottom] {
			icons::paint(&painter.with_clip_rect(region), icon, glyph, color);
		}
	} else {
		icons::paint(painter, icon, glyph, color);
	}
}

pub(crate) fn paint(
	painter: &egui::Painter,
	access: ChannelAccess,
	row: Rect,
	glyph: Rect,
	color: Color32,
	show_lock: bool,
) {
	if show_lock && access.limited() {
		let badge = lock_badge(glyph);
		icons::paint(painter, Icon::Lock, badge, color);
	}
	if access.hidden() {
		// A lock matches the locked voice rows, so every channel you cannot open reads the same.
		let center = Pos2::new(row.right() - SCROLL - EYE * 0.5, row.center().y);
		icons::paint(
			painter,
			Icon::Lock,
			Rect::from_center_size(center, Vec2::splat(EYE)),
			color,
		);
	}
}

fn lock_badge(glyph: Rect) -> Rect {
	Rect::from_center_size(
		glyph.min + Vec2::new(glyph.width() * LOCK_U, glyph.height() * LOCK_V),
		Vec2::splat(LOCK),
	)
}

/// The row's state words for tooltips and accessible names.
///
/// Hidden and limited wording follows the interface language from the Show Hidden Channels
/// catalog keys; muted keeps the upstream English word until a catalog key covers it.
pub(crate) fn label(access: ChannelAccess) -> String {
	let muted = access.muted();
	if !muted && !access.hidden() && !access.limited() {
		return String::new();
	}
	let mut label = String::new();
	if muted {
		label.push_str(" · Muted");
	}
	if access.hidden() {
		label.push_str(" · ");
		label.push_str(&crate::i18n::translate(if access.limited() {
			"hidden-channel-limited-label"
		} else {
			"hidden-channel-label"
		}));
	} else if access.limited() {
		label.push_str(" · Limited");
	}
	label
}
