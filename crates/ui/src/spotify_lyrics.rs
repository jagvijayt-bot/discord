//! Synced lyrics for the Spotify Dynamic Island: LRC parsing, settings and painting.
//!
//! Lyrics are opt-in and off by default: looking a track up sends its title, artist, album
//! and duration to lrclib.net. The desktop side fetches and bounds the response off the UI
//! thread and keeps only the current and previous track's parsed lines in memory; this
//! module only parses (a pure function), holds the opt-in settings, and paints the strip.

use crate::{design, motion, spotify_island::SpotifyTrack};
use egui::{Color32, FontId, Id, Order, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use std::{
	sync::Arc,
	time::{Duration, Instant},
};

/// Most lyric lines one track keeps, whatever the response holds.
pub const MAX_LINES: usize = 2000;

const PUBLISHED: &str = "spotify-lyrics-state";
const ISLAND_ID: &str = "spotify-dynamic-island";
const ISLAND_STRIP_HEIGHT: f32 = 34.0;
const STRIP_LINES: f32 = 3.0;
const BAR_HEIGHT: f32 = 42.0;

/// Where the lyrics show while they are switched on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
	/// Switched on but not drawn.
	Off,
	/// Inside the expanded Dynamic Island, under the transport controls.
	InIsland,
	/// A slim bar under the island at the top of the window.
	#[default]
	TopBar,
}

/// Persisted Spotify lyrics options: the opt-in switch and the strip's placement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
	/// Off by default; turning it on sends track metadata to lrclib.net.
	pub enabled: bool,
	pub position: Position,
}

/// One parsed lyric line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
	/// When the line starts, in milliseconds from the start of the track.
	pub at_ms: u64,
	pub text: String,
}

/// Parsed lyrics for one track, sorted by time.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
	pub lines: Vec<Line>,
	/// True for LRC timestamps; false for evenly spread plain lyrics.
	pub synced: bool,
}

/// Parses LRC `[mm:ss]` / `[mm:ss.xx]` lines, keeping at most [`MAX_LINES`].
///
/// Several timestamps may prefix one line, for a repeated chorus. Blank text, lines without
/// a valid timestamp and malformed timestamps are ignored; the result is sorted by time.
pub fn parse_lrc(text: &str) -> Lyrics {
	let mut lines = Vec::new();
	for raw in text.lines() {
		if lines.len() >= MAX_LINES {
			break;
		}
		let mut rest = raw.trim_start();
		let mut stamps = Vec::new();
		let mut valid = true;
		while let Some(tail) = rest.strip_prefix('[') {
			let Some(end) = tail.find(']') else {
				valid = false;
				break;
			};
			let Some(at) = parse_timestamp(&tail[..end]) else {
				valid = false;
				break;
			};
			stamps.push(at);
			rest = tail[end + 1..].trim_start();
		}
		let text = rest.trim();
		if !valid || stamps.is_empty() || text.is_empty() {
			continue;
		}
		for at in stamps {
			if lines.len() >= MAX_LINES {
				break;
			}
			lines.push(Line {
				at_ms: at,
				text: text.to_owned(),
			});
		}
	}
	lines.sort_by_key(|line| line.at_ms);
	Lyrics {
		lines,
		synced: true,
	}
}

/// Spreads plain lyrics evenly over the track, since they carry no timestamps.
pub fn parse_plain(text: &str, duration_ms: u64) -> Lyrics {
	let texts: Vec<&str> = text
		.lines()
		.map(str::trim)
		.filter(|line| !line.is_empty())
		.take(MAX_LINES)
		.collect();
	let duration = duration_ms.max(1);
	let lead = 1_000.min(duration / 10);
	let span = duration.saturating_sub(lead).max(1);
	let count = texts.len().max(1) as u64;
	Lyrics {
		lines: texts
			.into_iter()
			.enumerate()
			.map(|(index, text)| Line {
				at_ms: lead + span * index as u64 / count,
				text: text.to_owned(),
			})
			.collect(),
		synced: false,
	}
}

/// `[m]m:ss`, `[mm:ss.xx]` or `[mm:ss.xxx]` in milliseconds.
fn parse_timestamp(value: &str) -> Option<u64> {
	let (minutes, rest) = value.split_once(':')?;
	if minutes.is_empty() || minutes.len() > 3 || !minutes.bytes().all(|byte| byte.is_ascii_digit())
	{
		return None;
	}
	let (seconds, fraction) = match rest.split_once('.') {
		Some((seconds, fraction)) => (seconds, Some(fraction)),
		None => (rest, None),
	};
	if seconds.len() != 2 || !seconds.bytes().all(|byte| byte.is_ascii_digit()) {
		return None;
	}
	let seconds: u64 = seconds.parse().ok()?;
	if seconds >= 60 {
		return None;
	}
	let minutes: u64 = minutes.parse().ok()?;
	let fraction_ms = match fraction {
		None => 0,
		Some(fraction) => {
			if fraction.is_empty()
				|| fraction.len() > 3
				|| !fraction.bytes().all(|byte| byte.is_ascii_digit())
			{
				return None;
			}
			let value: u64 = fraction.parse().ok()?;
			match fraction.len() {
				1 => value * 100,
				2 => value * 10,
				_ => value,
			}
		}
	};
	Some((minutes * 60 + seconds) * 1_000 + fraction_ms)
}

impl Lyrics {
	/// Index of the line sounding at `position_ms`; 0 before the first line.
	fn index_at(&self, position_ms: u64) -> usize {
		self.lines
			.partition_point(|line| line.at_ms <= position_ms)
			.saturating_sub(1)
	}

	/// Continuous scroll position in lines, so the strip glides between timestamps.
	fn scroll_target(&self, position_ms: u64, index: usize) -> f32 {
		let Some(line) = self.lines.get(index) else {
			return 0.0;
		};
		let Some(next) = self.lines.get(index + 1) else {
			return index as f32;
		};
		let span = next.at_ms.saturating_sub(line.at_ms);
		if span == 0 {
			return index as f32;
		}
		let elapsed = position_ms.saturating_sub(line.at_ms).min(span);
		index as f32 + elapsed as f32 / span as f32
	}
}

#[derive(Clone)]
struct Published {
	settings: Settings,
	lyrics: Option<Arc<Lyrics>>,
	key: String,
}

/// Publishes this frame's lyrics and options for the island and the top bar to read.
pub fn publish(ctx: &egui::Context, settings: Settings, lyrics: Option<Arc<Lyrics>>, key: String) {
	ctx.data_mut(|data| {
		data.insert_temp(
			Id::unique(PUBLISHED),
			Published {
				settings,
				lyrics,
				key,
			},
		);
	});
}

fn published(ctx: &egui::Context) -> Option<Published> {
	ctx.data(|data| data.get_temp::<Published>(Id::unique(PUBLISHED)))
}

/// Height an island lyric strip needs; the caller reserves it and passes the rect on.
pub fn island_strip_height() -> f32 {
	ISLAND_STRIP_HEIGHT
}

/// Whether this frame's lyrics are switched on, placed in the island, and present.
///
/// The island lets this decide whether to grow its expanded card by [`island_strip_height`].
pub fn in_island(ctx: &egui::Context) -> bool {
	published(ctx).is_some_and(|state| {
		state.settings.enabled
			&& state.settings.position == Position::InIsland
			&& state
				.lyrics
				.as_ref()
				.is_some_and(|lyrics| !lyrics.lines.is_empty())
	})
}

/// Extra height the expanded island reserves for the strip; `0.0` when it does not show.
pub fn island_extra_height(ctx: &egui::Context) -> f32 {
	if in_island(ctx) {
		ISLAND_STRIP_HEIGHT
	} else {
		0.0
	}
}

/// Draws the strip inside the expanded island at `rect`. Returns whether it drew anything.
///
/// The caller passes the already-interpolated island accent and fade (`alpha`, which follows
/// the island's expand animation). Nothing is drawn unless the owner chose [`Position::InIsland`].
pub fn paint_in_island(
	ctx: &egui::Context,
	painter: &egui::Painter,
	rect: Rect,
	track: &SpotifyTrack,
	accent: Color32,
	alpha: f32,
) -> bool {
	let Some(state) = published(ctx) else {
		return false;
	};
	if !state.settings.enabled || state.settings.position != Position::InIsland || track.is_ad {
		return false;
	}
	let Some(lyrics) = state.lyrics.as_deref() else {
		return false;
	};
	let position = track.interpolated_position_ms(Instant::now());
	let id = Id::unique("spotify-lyrics-island").with(state.key.as_str());
	paint_strip(ctx, painter, rect, lyrics, position, accent, alpha, id)
}

/// Draws the slim lyrics bar under the island when the owner chose [`Position::TopBar`].
pub fn show_bar(ctx: &egui::Context, track: &SpotifyTrack) {
	let Some(state) = published(ctx) else {
		return;
	};
	if !state.settings.enabled || state.settings.position != Position::TopBar || track.is_ad {
		return;
	}
	let Some(lyrics) = state.lyrics.as_deref() else {
		return;
	};
	if lyrics.lines.is_empty() {
		return;
	}
	let screen = ctx.content_rect();
	let island = ctx.data(|data| data.get_temp::<Rect>(Id::unique(ISLAND_ID).with("rect")));
	let top = island.map_or(6.0, |rect| rect.bottom() + 6.0);
	let width = (screen.width() - 360.0).clamp(220.0, 560.0);
	let rect = Rect::from_center_size(
		pos2(screen.center().x, top + BAR_HEIGHT * 0.5),
		vec2(width, BAR_HEIGHT),
	);
	let colors = design::palette_for(ctx);
	let position = track.interpolated_position_ms(Instant::now());
	let id = Id::unique("spotify-lyrics-bar").with(state.key.as_str());
	let inner = Rect::from_min_max(rect.min + vec2(16.0, 4.0), rect.max - vec2(16.0, 4.0));
	egui::Area::new(Id::unique("spotify-lyrics-bar-area"))
		.order(Order::Foreground)
		.fixed_pos(rect.min)
		.interactable(false)
		.show(ctx, |ui| {
			ui.set_min_size(rect.size());
			ui.set_max_size(rect.size());
			let (shown, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
			let painter = ui.painter().with_clip_rect(shown.shrink(1.0));
			painter.rect_filled(
				shown,
				shown.height() * 0.5,
				Color32::from_rgba_unmultiplied(11, 13, 17, 226),
			);
			painter.rect_stroke(
				shown,
				shown.height() * 0.5,
				Stroke::new(1.0, Color32::from_white_alpha(30)),
				StrokeKind::Inside,
			);
			paint_strip(
				ctx,
				&painter,
				inner,
				lyrics,
				position,
				colors.accent,
				1.0,
				id,
			);
		});
	if track.playing {
		ctx.request_repaint_after(Duration::from_millis(80));
	}
}

/// Settings > Plugins controls for the lyrics opt-in and placement.
pub fn settings_ui(ui: &mut egui::Ui, settings: &mut Settings) {
	design::card_divider(ui);
	design::switch(
		ui,
		"spotify-lyrics-switch",
		Some("spotify-lyrics-privacy"),
		&mut settings.enabled,
	);
	if !settings.enabled {
		return;
	}
	ui.add_space(2.0);
	ui.label(
		egui::RichText::new(crate::i18n::translate("spotify-lyrics-position"))
			.size(13.0)
			.color(design::palette(ui).muted),
	);
	let selected = match settings.position {
		Position::InIsland => 0,
		Position::TopBar => 1,
		Position::Off => 2,
	};
	if let Some(index) = design::segmented(
		ui,
		&[
			"spotify-lyrics-position-island",
			"spotify-lyrics-position-top",
			"spotify-lyrics-position-off",
		],
		selected,
	) {
		settings.position = match index {
			0 => Position::InIsland,
			1 => Position::TopBar,
			_ => Position::Off,
		};
	}
}

#[allow(clippy::too_many_arguments)]
fn paint_strip(
	ctx: &egui::Context,
	painter: &egui::Painter,
	rect: Rect,
	lyrics: &Lyrics,
	position_ms: u64,
	accent: Color32,
	alpha: f32,
	id: Id,
) -> bool {
	if lyrics.lines.is_empty() || rect.height() < 9.0 || rect.width() < 24.0 {
		return false;
	}
	let index = lyrics.index_at(position_ms);
	let target = lyrics.scroll_target(position_ms, index);
	let shown = motion::spring(ctx, motion::Fx::Popups, id, target, 0.32)
		.clamp(-1.0, lyrics.lines.len() as f32 + 1.0);
	let line_height = rect.height() / STRIP_LINES;
	let painter = painter.with_clip_rect(rect);
	let start = (shown.floor().max(0.0) as usize).saturating_sub(1);
	let end = (shown.ceil().max(0.0) as usize + 1).min(lyrics.lines.len() - 1);
	let font_active = FontId::new(
		(line_height * 0.46).clamp(10.0, 14.0),
		design::semibold_family(ctx),
	);
	let font_idle = FontId::new(
		(line_height * 0.40).clamp(9.0, 12.5),
		design::medium_family(ctx),
	);
	for (i, line) in lyrics.lines.iter().enumerate().take(end + 1).skip(start) {
		let offset = i as f32 - shown;
		let weight = (1.0 - offset.abs()).clamp(0.0, 1.0);
		if weight <= 0.02 {
			continue;
		}
		let color = design::mix(
			Color32::from_rgb(154, 163, 178),
			Color32::from_rgb(247, 249, 253),
			0.25 + 0.75 * weight,
		);
		let fade = alpha * (0.28 + 0.72 * weight);
		let y = rect.center().y + offset * line_height;
		let font = if weight >= 0.5 {
			font_active.clone()
		} else {
			font_idle.clone()
		};
		let galley = fitted(
			&painter,
			&line.text,
			font,
			color.gamma_multiply(fade),
			rect.width(),
		);
		if weight > 0.55 {
			let glow = Rect::from_center_size(
				pos2(rect.center().x, y),
				vec2(rect.width(), line_height * 0.86),
			);
			painter.rect_filled(
				glow,
				line_height * 0.43,
				accent.gamma_multiply(0.10 * weight * alpha),
			);
		}
		painter.galley(
			pos2(
				rect.center().x - galley.size().x * 0.5,
				y - galley.size().y * 0.5,
			),
			galley,
			Color32::WHITE,
		);
	}
	true
}

/// One line, ellipsized when it does not fit the strip's width.
fn fitted(
	painter: &egui::Painter,
	text: &str,
	font: FontId,
	color: Color32,
	max_width: f32,
) -> Arc<egui::Galley> {
	let full = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
	if full.size().x <= max_width {
		return full;
	}
	let chars: Vec<char> = text.chars().collect();
	let mut lo = 0usize;
	let mut hi = chars.len();
	while lo < hi {
		let mid = (lo + hi).div_ceil(2);
		let mut candidate: String = chars[..mid].iter().collect();
		candidate.push('…');
		if painter
			.layout_no_wrap(candidate, font.clone(), color)
			.size()
			.x
			<= max_width
		{
			lo = mid;
		} else {
			hi = mid - 1;
		}
	}
	let mut out: String = chars[..lo].iter().collect();
	out.push('…');
	painter.layout_no_wrap(out, font, color)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn lrc_parsing_sorts_timestamps_and_ignores_noise() {
		let text = "[ar:Artist]\n[00:12.50] second \n[00:10]first\n[00:20.00][00:30.25]twice\n\nplain words\n[00:40.00]\n[bad]ignored\n[0:42]last";
		let lyrics = parse_lrc(text);
		let rows: Vec<(u64, &str)> = lyrics
			.lines
			.iter()
			.map(|line| (line.at_ms, line.text.as_str()))
			.collect();
		assert_eq!(
			rows,
			[
				(10_000, "first"),
				(12_500, "second"),
				(20_000, "twice"),
				(30_250, "twice"),
				(42_000, "last"),
			]
		);
		assert!(lyrics.synced);
		let capped = parse_lrc(&"[00:01.00]x\n".repeat(MAX_LINES + 25));
		assert_eq!(capped.lines.len(), MAX_LINES);
	}

	#[test]
	fn plain_lyrics_spread_over_the_track_in_order() {
		let lyrics = parse_plain("one\n\ntwo\nthree\n", 60_000);
		let times: Vec<u64> = lyrics.lines.iter().map(|line| line.at_ms).collect();
		assert_eq!(lyrics.lines.len(), 3);
		assert!(!lyrics.synced);
		assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
		assert_eq!(times[0], 1_000);
	}
}
