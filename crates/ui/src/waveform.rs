//! Voice-message waveform: the 256-bucket bars with their played/unplayed split, the progress
//! cursor, click-to-scrub, and the 1× / 1.5× / 2× speed chips. Painting and pointer maths only;
//! [`crate::audio`] owns playback, decoding and the commands these controls raise.
use egui::{Align2, FontId, Rect, Vec2};

/// Height of the bar strip, and so of the row that holds it.
pub const HEIGHT: f32 = 32.0;
/// Distance between bar centres; bars stay this narrow however wide the card is.
const PITCH: f32 = 4.0;
const BAR: f32 = 2.0;
/// More bars than this read as noise rather than as a waveform.
const MAX_BARS: usize = 80;
/// Bars never vanish: silence keeps a stub, so the strip stays a single shape.
pub const MIN_BAR: f32 = 3.0;
pub const MAX_BAR: f32 = 28.0;
/// One arrow-key press moves the position by this many seconds.
const KEY_STEP: f64 = 1.0;
const CHIP: Vec2 = Vec2::new(34.0, 17.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speed {
	#[default]
	Normal,
	Fast,
	Faster,
}

impl Speed {
	pub const ALL: [Self; 3] = [Self::Normal, Self::Fast, Self::Faster];
	/// Playback rate in multiples of real time.
	pub fn rate(self) -> f32 {
		match self {
			Self::Normal => 1.0,
			Self::Fast => 1.5,
			Self::Faster => 2.0,
		}
	}
	/// Chip label, e.g. `1.5×`.
	pub fn label(self) -> String {
		format!("{}×", self.rate())
	}
}

/// Played fraction (0..=1) for a pointer `x` points into a waveform `width` points wide, clamped
/// at both ends. A degenerate or non-finite geometry pins to the start.
pub fn fraction_at(x: f32, width: f32) -> f32 {
	if !x.is_finite() || !width.is_finite() || width <= 0.0 {
		return 0.0;
	}
	(x / width).clamp(0.0, 1.0)
}

/// Largest bucket of the `bars` groups that carry one bar, as a 0..=1 amplitude. Neighbouring
/// buckets share a bar, so a waveform shorter than the strip spreads instead of dropping buckets.
pub fn bucket_peak(buckets: &[u8], bar: usize, bars: usize) -> f32 {
	if buckets.is_empty() || bars == 0 || bar >= bars {
		return 0.0;
	}
	let start = bar * buckets.len() / bars;
	let end = ((bar + 1) * buckets.len() / bars)
		.max(start + 1)
		.min(buckets.len());
	let peak = buckets
		.get(start..end)
		.and_then(|group| group.iter().copied().max())
		.unwrap_or(0);
	f32::from(peak) / 255.0
}

/// Bar height for a 0..=1 amplitude, including the silent stub.
pub fn bar_height(peak: f32) -> f32 {
	let peak = if peak.is_finite() {
		peak.clamp(0.0, 1.0)
	} else {
		0.0
	};
	MIN_BAR + peak * (MAX_BAR - MIN_BAR)
}

/// Bars and progress cursor sized to the available width, with click, drag and keyboard scrubbing.
/// `position`, in seconds, is moved while dragging so the preview follows the pointer; the returned
/// seconds are a seek the player should commit: a click, a release, or a key press.
pub fn waveform_ui(
	ui: &mut egui::Ui,
	buckets: &[u8],
	position: &mut f64,
	duration: f64,
	enabled: bool,
	playing: bool,
	colors: &crate::design::Palette,
) -> Option<f64> {
	let enabled = enabled && ui.is_enabled() && duration > 0.0;
	let (rect, response) = ui.allocate_exact_size(
		egui::vec2(ui.available_width().max(1.0), HEIGHT),
		if enabled {
			egui::Sense::click_and_drag()
		} else {
			egui::Sense::hover()
		},
	);
	let before = *position;
	let mut commit = false;
	if enabled
		&& (response.clicked() || response.dragged() || response.drag_stopped())
		&& let Some(pointer) = response.interact_pointer_pos()
	{
		// Dragging only previews; each seek restarts decoding, so commit on click or release.
		*position = f64::from(fraction_at(pointer.x - rect.left(), rect.width())) * duration;
		commit = !response.dragged();
	}
	if enabled && response.has_focus() {
		ui.input_mut(|input| {
			for (key, value) in [
				(egui::Key::ArrowLeft, *position - KEY_STEP),
				(egui::Key::ArrowRight, *position + KEY_STEP),
				(egui::Key::Home, 0.0),
				(egui::Key::End, duration),
			] {
				if input.consume_key(egui::Modifiers::NONE, key) {
					*position = value.clamp(0.0, duration);
					commit = true;
				}
			}
		});
	}
	if playing && ui.is_rect_visible(rect) {
		ui.ctx()
			.request_repaint_after(std::time::Duration::from_millis(100));
	}
	let played = if duration > 0.0 {
		(*position / duration).clamp(0.0, 1.0) as f32
	} else {
		0.0
	};
	let bars = ((rect.width() / PITCH).floor() as usize).clamp(1, MAX_BARS);
	for index in 0..bars {
		let height = bar_height(bucket_peak(buckets, index, bars));
		let x = rect.left() + (index as f32 + 0.5) * rect.width() / bars as f32;
		// A bar reads as played once its centre passes the cursor.
		let lit = (index as f32 + 0.5) / bars as f32 <= played;
		ui.painter().rect_filled(
			Rect::from_center_size(egui::pos2(x, rect.center().y), egui::vec2(BAR, height)),
			1,
			if lit {
				colors.text_strong
			} else {
				colors.muted.gamma_multiply(0.65)
			},
		);
	}
	// The cursor marks the split for the eye, so it keeps its own colour over both the lit and the
	// unlit bars and stays a whole bar clear of either edge.
	let cursor = rect.left() + (played * rect.width()).clamp(1.0, (rect.width() - 1.0).max(1.0));
	ui.painter().rect_filled(
		Rect::from_center_size(
			egui::pos2(cursor, rect.center().y),
			egui::vec2(BAR, MAX_BAR.min(rect.height())),
		),
		1,
		colors.accent,
	);
	if response.has_focus() {
		ui.painter().rect_stroke(
			rect,
			3,
			egui::Stroke::new(1.0, colors.accent),
			egui::StrokeKind::Inside,
		);
	}
	response.widget_info(|| {
		egui::WidgetInfo::slider(
			enabled,
			*position,
			crate::i18n::translate("audio-waveform-seek-voice-message"),
		)
	});
	response.on_hover_text(crate::i18n::translate("audio-waveform-seek-voice-message"));
	(commit && *position != before).then_some(*position)
}

/// The 1× / 1.5× / 2× chips: one exclusive choice, sized to sit in a card's caption row. Returns
/// true when the pointer picked another rate this frame.
pub fn speed_ui(
	ui: &mut egui::Ui,
	speed: &mut Speed,
	enabled: bool,
	colors: &crate::design::Palette,
) -> bool {
	let enabled = enabled && ui.is_enabled();
	let font = FontId::new(11.0, crate::design::semibold_family(ui.ctx()));
	// A right-to-left row places its first widget on the right; keep 1× nearest the caption there.
	let right_to_left = ui.layout().main_dir() == egui::Direction::RightToLeft;
	let mut changed = false;
	for index in 0..Speed::ALL.len() {
		let option = Speed::ALL[if right_to_left {
			Speed::ALL.len() - 1 - index
		} else {
			index
		}];
		let label = option.label();
		let selected = option == *speed;
		let (rect, response) = ui.allocate_exact_size(
			CHIP,
			if enabled {
				egui::Sense::click()
			} else {
				egui::Sense::hover()
			},
		);
		let hot = enabled && response.hovered();
		let lit = crate::motion::hover(
			ui,
			crate::motion::Fx::Hover,
			response.id.with("lit"),
			hot && !selected,
			2.0,
		);
		if selected {
			ui.painter().rect_filled(rect, 4, colors.text_strong);
		} else if lit > 0.0 {
			ui.painter()
				.rect_filled(rect, 4, colors.hover.gamma_multiply(lit));
		}
		if response.has_focus() {
			ui.painter().rect_stroke(
				rect.shrink(1.0),
				4,
				egui::Stroke::new(1.0, colors.accent),
				egui::StrokeKind::Inside,
			);
		}
		let ink = if !enabled {
			colors.muted.gamma_multiply(0.5)
		} else if selected {
			colors.raised
		} else if hot {
			colors.text_strong
		} else {
			colors.muted
		};
		ui.painter().text(
			rect.center(),
			Align2::CENTER_CENTER,
			&label,
			font.clone(),
			ink,
		);
		let tooltip = format!("{}: {label}", crate::i18n::translate("audio-speed"));
		response.widget_info(|| {
			egui::WidgetInfo::selected(egui::Role::RadioButton, enabled, selected, &tooltip)
		});
		if enabled && response.on_hover_text(&tooltip).clicked() && !selected {
			*speed = option;
			changed = true;
		}
	}
	changed
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn pointer_fraction_clamps_at_both_edges_and_survives_degenerate_geometry() {
		assert_eq!(fraction_at(0.0, 100.0), 0.0);
		assert_eq!(fraction_at(100.0, 100.0), 1.0);
		assert_eq!(fraction_at(25.0, 100.0), 0.25);
		assert_eq!(
			fraction_at(-40.0, 100.0),
			0.0,
			"a drag left of the strip pins"
		);
		assert_eq!(fraction_at(140.0, 100.0), 1.0, "a drag past the strip pins");
		for (x, width) in [
			(0.0, 0.0),
			(50.0, 0.0),
			(50.0, -10.0),
			(f32::NAN, 100.0),
			(50.0, f32::INFINITY),
		] {
			assert_eq!(fraction_at(x, width), 0.0, "{x}/{width}");
		}
	}

	#[test]
	fn buckets_become_bar_heights_without_dropping_short_waveforms() {
		assert_eq!(bar_height(0.0), MIN_BAR);
		assert_eq!(bar_height(1.0), MAX_BAR);
		assert_eq!(bar_height(9.0), MAX_BAR);
		assert_eq!(bar_height(f32::NAN), MIN_BAR);
		assert!((bar_height(0.5) - (MIN_BAR + MAX_BAR) / 2.0).abs() < 0.01);
		// 256 buckets over 80 bars: each bar reports the loudest bucket of its group.
		let mut buckets = vec![0; 256];
		for (bar, sound) in [(0, 255), (39, 51), (79, 102)] {
			buckets[bar * 256 / 80] = sound;
		}
		assert_eq!(bucket_peak(&buckets, 0, 80), 1.0);
		assert_eq!(bar_height(bucket_peak(&buckets, 0, 80)), MAX_BAR);
		assert!((bucket_peak(&buckets, 39, 80) - 0.2).abs() < 0.01);
		assert!((bucket_peak(&buckets, 79, 80) - 0.4).abs() < 0.01);
		assert_eq!(bucket_peak(&buckets, 10, 80), 0.0);
		// A waveform shorter than the strip repeats its last bucket rather than panicking or
		// leaving the right-hand bars empty.
		assert_eq!(bucket_peak(&[0, 255], 7, 8), 1.0);
		assert!((bucket_peak(&[200], 3, 8) - 200.0 / 255.0).abs() < 0.001);
		assert_eq!(bucket_peak(&[], 0, 8), 0.0);
		assert_eq!(bucket_peak(&[255], 8, 8), 0.0);
		assert_eq!(bucket_peak(&[255], 0, 0), 0.0);
	}

	#[test]
	fn speed_chips_map_to_playback_rates() {
		assert_eq!(
			Speed::ALL.map(Speed::rate),
			[1.0, 1.5, 2.0],
			"the chips cover real time and both fast rates"
		);
		assert_eq!(
			Speed::ALL.map(Speed::label),
			["1×".to_owned(), "1.5×".to_owned(), "2×".to_owned()]
		);
		assert_eq!(
			Speed::default(),
			Speed::Normal,
			"voice messages start at 1×"
		);
	}
}
