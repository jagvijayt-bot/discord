//! Morphing Dynamic Island for live Spotify playback (and compact status notices).
//!
//! Renders a sleek top-center obsidian/frosted-glass capsule that smoothly springs
//! between a compact now-playing pill (album art, title/artist, 3-bar equalizer) and an
//! expanded player card (56x56 album art with ambient glow, title/artist/album, seekable
//! progress bar, and tactile transport controls). Collapses cleanly to zero pixels and
//! zero repaints when inactive or disabled.

use crate::{design, icons, motion};
use egui::{
	Align2, Color32, ColorImage, CornerRadius, FontId, Id, Order, Pos2, Rect, Sense, Shadow, Shape,
	Stroke, StrokeKind, TextureHandle, TextureOptions, Vec2, epaint::RectShape, pos2, vec2,
};
use std::{
	sync::Arc,
	time::{Duration, Instant},
};

const COMPACT_HEIGHT: f32 = 28.0;
const COMPACT_MIN_WIDTH: f32 = 174.0;
const COMPACT_MAX_WIDTH: f32 = 248.0;
const EXPANDED_WIDTH: f32 = 316.0;
const EXPANDED_HEIGHT: f32 = 146.0;
const STATUS_PILL_HEIGHT: f32 = 26.0;
const STATUS_PILL_MIN_WIDTH: f32 = 132.0;
const STATUS_PILL_MAX_WIDTH: f32 = 232.0;
const HOVER_GRACE_SECS: f64 = 0.34;
const SEEK_HOLD_SECS: f64 = 1.10;
const SPOTIFY_GREEN: Color32 = Color32::from_rgb(30, 215, 96);

/// Repeat state cycled by the island's repeat button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
	#[default]
	Off,
	/// Repeat the whole queue or context.
	All,
	/// Repeat the current track.
	One,
}

impl RepeatMode {
	/// The next state in the button's off -> all -> one cycle.
	pub(crate) fn next(self) -> Self {
		match self {
			Self::Off => Self::All,
			Self::All => Self::One,
			Self::One => Self::Off,
		}
	}

	/// Tooltip naming the state the button is currently in.
	fn key(self) -> &'static str {
		match self {
			Self::Off => "spotify-island-repeat-off",
			Self::All => "spotify-island-repeat-all",
			Self::One => "spotify-island-repeat-one",
		}
	}
}

/// Media control command emitted by the Dynamic Island UI for the desktop bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpotifyCommand {
	TogglePlayPause,
	Next,
	Previous,
	/// Target playback position in milliseconds.
	Seek(u64),
	/// Playback volume as a whole percentage, 0..=100.
	SetVolume(u8),
	SetShuffle(bool),
	SetRepeat(RepeatMode),
}

/// Optional non-media status shown as a sleek compact pill when no track is playing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatusHint {
	/// Active voice call channel name.
	VoiceCall(String),
	/// Update currently downloading or ready to apply.
	UpdateBusy(String),
}

/// Where the island's accent colour comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccentSource {
	/// The most vivid colour in the current album art.
	#[default]
	AlbumArt,
	/// The active app theme's accent (`design::palette`).
	Theme,
}

/// How the island paints its capsule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundStyle {
	/// Frosted glass when Liquid Glass is on, otherwise a near-opaque card.
	#[default]
	Glass,
	/// An opaque themed card.
	Solid,
}

/// Device-local style choices for the Spotify Dynamic Island. Defaults match the island's
/// original look: album-art accent, compact start and glass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
	pub accent_source: AccentSource,
	/// Open the expanded player when a track starts instead of the compact pill.
	pub start_expanded: bool,
	pub background: BackgroundStyle,
}

/// Snapshot of the currently playing (or paused) media track.
#[derive(Clone)]
pub struct SpotifyTrack {
	pub title: String,
	pub artist: String,
	pub album: String,
	pub duration_ms: u64,
	pub position_ms: u64,
	pub playing: bool,
	pub is_ad: bool,
	/// Monotonic timestamp when `position_ms` was measured, for smooth local interpolation.
	pub updated_at: Option<Instant>,
	/// Decoded album artwork, shared cheaply across frames.
	pub artwork: Option<Arc<ColorImage>>,
	/// Monotonic or content-derived key that changes whenever `artwork` changes.
	pub artwork_key: u64,
	pub can_seek: bool,
}

impl Default for SpotifyTrack {
	fn default() -> Self {
		Self {
			title: String::new(),
			artist: String::new(),
			album: String::new(),
			duration_ms: 0,
			position_ms: 0,
			playing: false,
			is_ad: false,
			updated_at: None,
			artwork: None,
			artwork_key: 0,
			can_seek: true,
		}
	}
}

impl SpotifyTrack {
	/// Whether the track carries visible media metadata.
	pub fn is_present(&self) -> bool {
		self.is_ad || !self.title.trim().is_empty()
	}

	/// Stable lowercase identity used to detect track changes.
	pub fn track_key(&self) -> String {
		if self.is_ad {
			return "spotify:ad".to_owned();
		}
		format!(
			"{}|{}",
			self.artist.trim().to_lowercase(),
			self.title.trim().to_lowercase()
		)
	}

	/// Smoothly interpolated playback position at `now`, clamped to `duration_ms` when known.
	pub fn interpolated_position_ms(&self, now: Instant) -> u64 {
		let base = if self.playing
			&& let Some(updated) = self.updated_at
		{
			let elapsed = now.saturating_duration_since(updated).as_millis();
			let delta = u64::try_from(elapsed).unwrap_or(u64::MAX);
			self.position_ms.saturating_add(delta)
		} else {
			self.position_ms
		};
		if self.duration_ms > 0 {
			base.min(self.duration_ms)
		} else {
			base
		}
	}

	/// Normalized playback progress in `0.0..=1.0`.
	pub fn progress(&self, now: Instant) -> f32 {
		if self.duration_ms == 0 {
			return 0.0;
		}
		let pos = self.interpolated_position_ms(now);
		clamp_progress(pos as f32 / self.duration_ms as f32)
	}
}

struct DemoTrackSpec {
	title: &'static str,
	artist: &'static str,
	album: &'static str,
	duration_ms: u64,
	initial_pos_ms: u64,
	colors: [Color32; 3],
}

/// The previous track kept for the crossfade whenever the track changes.
struct TrackTransition {
	from: SpotifyTrack,
	cover: Option<TextureHandle>,
	accent: Color32,
	start: f64,
}

/// The previous track's art and text, resolved for peer painting during a track change.
struct TransitionPaint {
	from: SpotifyTrack,
	cover: Option<egui::TextureId>,
	accent: Color32,
	eased: f32,
}

/// Paint-only fade and slide applied to the album art and metadata.
#[derive(Clone, Copy)]
struct TrackReveal {
	alpha: f32,
	offset: f32,
}

impl Default for TrackReveal {
	fn default() -> Self {
		Self {
			alpha: 1.0,
			offset: 0.0,
		}
	}
}

impl TrackReveal {
	fn new(eased: f32, offset: f32) -> Self {
		Self {
			alpha: eased,
			offset,
		}
	}
}

/// Last painted morph values, so a target change after an idle gap re-seeds the springs
/// from where the capsule already is instead of snapping to the new size.
#[derive(Clone, Copy)]
struct MorphState {
	w: f32,
	h: f32,
	expand: f32,
	target_w: f32,
	target_h: f32,
	target_expand: f32,
}

const DEMO_TRACKS: [DemoTrackSpec; 3] = [
	DemoTrackSpec {
		title: "Midnight City",
		artist: "M83",
		album: "Hurry Up, We're Dreaming",
		duration_ms: 243_000,
		initial_pos_ms: 84_000,
		colors: [
			Color32::from_rgb(236, 72, 153),
			Color32::from_rgb(79, 70, 229),
			Color32::from_rgb(34, 211, 238),
		],
	},
	DemoTrackSpec {
		title: "Resonance",
		artist: "HOME",
		album: "Odyssey",
		duration_ms: 212_000,
		initial_pos_ms: 63_000,
		colors: [
			Color32::from_rgb(251, 146, 60),
			Color32::from_rgb(192, 38, 211),
			Color32::from_rgb(250, 204, 21),
		],
	},
	DemoTrackSpec {
		title: "Starlight",
		artist: "Muse",
		album: "Black Holes and Revelations",
		duration_ms: 240_000,
		initial_pos_ms: 95_000,
		colors: [
			Color32::from_rgb(16, 185, 129),
			Color32::from_rgb(14, 116, 144),
			Color32::from_rgb(163, 230, 53),
		],
	},
];

/// Persistent UI state for the Spotify Dynamic Island built-in plugin.
pub struct SpotifyState {
	/// Live track delivered by the desktop media bridge (when not in demo mode).
	pub track: Option<SpotifyTrack>,
	/// Enables the interactive 3-track offline showcase for `--demo` runs.
	pub demo_mode: bool,
	/// Whether the background media bridge is currently running.
	pub connected: bool,
	pending_command: Option<SpotifyCommand>,
	// Demo mode internal player state.
	demo_index: usize,
	demo_playing: bool,
	demo_position_ms: u64,
	demo_updated_at: Option<Instant>,
	demo_covers: [Option<Arc<ColorImage>>; 3],
	// Cached GPU texture & extracted vivid accent color keyed by artwork_key.
	cover_cache: Option<(u64, TextureHandle, Color32)>,
	smoothed_accent: Option<Color32>,
	// Morph & pointer interaction state.
	pinned: bool,
	last_hovered_at: Option<f64>,
	dragging_seek: bool,
	drag_progress: f32,
	seek_hold: Option<(f32, f64)>,
	last_track_key: String,
	/// Volume shown by the expanded card's slider and sent on release, 0..=100.
	volume: u8,
	/// Optimistic shuffle state; the players expose no read-back for it here.
	shuffle: bool,
	/// Optimistic repeat state, cycled by the repeat button.
	repeat: RepeatMode,
	/// Style choices from Settings > Plugins > Spotify Dynamic Island.
	pub settings: Settings,
	/// The previous track and artwork, kept for the track-change crossfade.
	transition: Option<TrackTransition>,
	/// Last frame's track, so a change can crossfade from it.
	last_shown_track: Option<SpotifyTrack>,
}

impl Default for SpotifyState {
	fn default() -> Self {
		Self {
			track: None,
			demo_mode: false,
			connected: false,
			pending_command: None,
			demo_index: 0,
			demo_playing: true,
			demo_position_ms: DEMO_TRACKS[0].initial_pos_ms,
			demo_updated_at: None,
			demo_covers: [None, None, None],
			cover_cache: None,
			smoothed_accent: None,
			pinned: false,
			last_hovered_at: None,
			dragging_seek: false,
			drag_progress: 0.0,
			seek_hold: None,
			last_track_key: String::new(),
			volume: 100,
			shuffle: false,
			repeat: RepeatMode::Off,
			settings: Settings::default(),
			transition: None,
			last_shown_track: None,
		}
	}
}

impl SpotifyState {
	/// Replaces the live track snapshot from the desktop bridge.
	pub fn set_track(&mut self, track: Option<SpotifyTrack>) {
		if let Some(ref next) = track {
			if next.artwork_key == 0 {
				self.cover_cache = None;
			}
		} else {
			self.cover_cache = None;
			self.pinned = false;
			self.dragging_seek = false;
			self.seek_hold = None;
			self.transition = None;
			self.last_shown_track = None;
		}
		self.track = track;
	}

	/// Clears live playback state when the plugin is turned off.
	pub fn clear_track(&mut self) {
		self.track = None;
		self.cover_cache = None;
		self.pinned = false;
		self.dragging_seek = false;
		self.seek_hold = None;
		self.pending_command = None;
		self.transition = None;
		self.last_shown_track = None;
		self.volume = 100;
		self.shuffle = false;
		self.repeat = RepeatMode::Off;
	}

	/// Takes the latest user media command emitted by the Dynamic Island controls.
	pub fn take_command(&mut self) -> Option<SpotifyCommand> {
		self.pending_command.take()
	}

	/// Whether the island will currently render a media capsule this frame.
	pub fn is_showing_track(&self) -> bool {
		self.demo_mode || self.track.as_ref().is_some_and(SpotifyTrack::is_present)
	}

	/// Advances demo playback clock and returns the currently active demo track.
	fn current_demo_track(&mut self, now: Instant) -> SpotifyTrack {
		let spec = &DEMO_TRACKS[self.demo_index % DEMO_TRACKS.len()];
		if let Some(last) = self.demo_updated_at
			&& self.demo_playing
		{
			let dt = u64::try_from(now.saturating_duration_since(last).as_millis()).unwrap_or(0);
			let next_pos = self.demo_position_ms.saturating_add(dt);
			// Only roll over once playback passes the end, so an exact seek to the
			// duration still reads back as that position instead of skipping a track.
			if next_pos > spec.duration_ms {
				self.demo_index = (self.demo_index + 1) % DEMO_TRACKS.len();
				self.demo_position_ms = 0;
			} else {
				self.demo_position_ms = next_pos;
			}
		}
		self.demo_updated_at = Some(now);
		let idx = self.demo_index % DEMO_TRACKS.len();
		let spec = &DEMO_TRACKS[idx];
		let cover = self.demo_covers[idx]
			.get_or_insert_with(|| generate_demo_artwork(idx))
			.clone();
		SpotifyTrack {
			title: spec.title.to_owned(),
			artist: spec.artist.to_owned(),
			album: spec.album.to_owned(),
			duration_ms: spec.duration_ms,
			position_ms: self.demo_position_ms,
			playing: self.demo_playing,
			is_ad: false,
			updated_at: Some(now),
			artwork: Some(cover),
			artwork_key: 0xDE00_0000_u64 + idx as u64 + 1,
			can_seek: true,
		}
	}

	/// Handles a transport command against the local interactive demo player.
	pub fn apply_demo_command(&mut self, cmd: SpotifyCommand, now: Instant) {
		// Sync current position before applying mutations.
		let _ = self.current_demo_track(now);
		match cmd {
			SpotifyCommand::TogglePlayPause => {
				self.demo_playing = !self.demo_playing;
				self.demo_updated_at = Some(now);
			}
			SpotifyCommand::Next => {
				self.demo_index = (self.demo_index + 1) % DEMO_TRACKS.len();
				self.demo_position_ms = 0;
				self.demo_playing = true;
				self.demo_updated_at = Some(now);
			}
			SpotifyCommand::Previous => {
				if self.demo_position_ms > 3_500 {
					self.demo_position_ms = 0;
				} else {
					self.demo_index = (self.demo_index + DEMO_TRACKS.len() - 1) % DEMO_TRACKS.len();
					self.demo_position_ms = 0;
				}
				self.demo_updated_at = Some(now);
			}
			SpotifyCommand::Seek(ms) => {
				let dur = DEMO_TRACKS[self.demo_index % DEMO_TRACKS.len()].duration_ms;
				self.demo_position_ms = ms.min(dur);
				self.demo_updated_at = Some(now);
			}
			SpotifyCommand::SetVolume(volume) => self.volume = volume.min(100),
			SpotifyCommand::SetShuffle(on) => self.shuffle = on,
			SpotifyCommand::SetRepeat(mode) => self.repeat = mode,
		}
	}

	fn emit_command(&mut self, cmd: SpotifyCommand, now: Instant) {
		if self.demo_mode {
			self.apply_demo_command(cmd, now);
		} else {
			// Apply optimistic local feedback so controls feel instant while GSMTC catches up.
			match cmd {
				SpotifyCommand::SetVolume(volume) => self.volume = volume.min(100),
				SpotifyCommand::SetShuffle(on) => self.shuffle = on,
				SpotifyCommand::SetRepeat(mode) => self.repeat = mode,
				SpotifyCommand::TogglePlayPause
				| SpotifyCommand::Next
				| SpotifyCommand::Previous
				| SpotifyCommand::Seek(_) => {}
			}
			if let Some(track) = self.track.as_mut() {
				match cmd {
					SpotifyCommand::TogglePlayPause => {
						let cur = track.interpolated_position_ms(now);
						track.position_ms = cur;
						track.updated_at = Some(now);
						track.playing = !track.playing;
					}
					SpotifyCommand::Seek(ms) => {
						track.position_ms = if track.duration_ms > 0 {
							ms.min(track.duration_ms)
						} else {
							ms
						};
						track.updated_at = Some(now);
					}
					SpotifyCommand::Next | SpotifyCommand::Previous => {}
					SpotifyCommand::SetVolume(_)
					| SpotifyCommand::SetShuffle(_)
					| SpotifyCommand::SetRepeat(_) => {}
				}
			}
			self.pending_command = Some(cmd);
		}
	}

	fn ensure_cover_texture(
		&mut self,
		ctx: &egui::Context,
		track: &SpotifyTrack,
	) -> (Option<egui::TextureId>, Color32) {
		if let Some(ref image) = track.artwork
			&& track.artwork_key != 0
		{
			let needs_upload = self
				.cover_cache
				.as_ref()
				.is_none_or(|(key, _, _)| *key != track.artwork_key);
			if needs_upload {
				let accent = extract_accent_color(image);
				let handle = ctx.load_texture(
					format!("spotify-island-cover-{}", track.artwork_key),
					image.clone(),
					TextureOptions::LINEAR,
				);
				self.cover_cache = Some((track.artwork_key, handle, accent));
			}
		} else {
			self.cover_cache = None;
		}
		match &self.cover_cache {
			Some((_, handle, accent)) => (Some(handle.id()), *accent),
			None => (None, SPOTIFY_GREEN),
		}
	}

	/// Renders the Morphing Dynamic Island at top-center of the window.
	///
	/// When no media is active (and no status hint is provided), returns immediately
	/// with zero pixels drawn and zero repaints requested.
	pub fn show(
		&mut self,
		ctx: &egui::Context,
		uses_native_title_bar: bool,
		status_hint: Option<StatusHint>,
	) {
		let now_instant = Instant::now();
		let active_track = if self.demo_mode {
			Some(self.current_demo_track(now_instant))
		} else {
			self.track.clone().filter(SpotifyTrack::is_present)
		};

		let Some(track) = active_track else {
			self.pinned = false;
			self.dragging_seek = false;
			self.transition = None;
			self.last_shown_track = None;
			if let Some(hint) = status_hint {
				self.show_status_pill(ctx, uses_native_title_bar, &hint);
			}
			return;
		};

		let now = ctx.input(|i| i.time);
		let palette = design::palette_for(ctx);
		let track_key = track.track_key();
		if track_key != self.last_track_key {
			// Keep the outgoing track for the crossfade before the new cover replaces the cache.
			let previous = self.last_shown_track.clone();
			let previous_cover = self
				.cover_cache
				.as_ref()
				.map(|(_, handle, _)| handle.clone());
			let previous_accent = self.smoothed_accent.unwrap_or_else(|| {
				self.cover_cache
					.as_ref()
					.map_or(SPOTIFY_GREEN, |(_, _, accent)| *accent)
			});
			let animate = motion::on(ctx, motion::Fx::Pages) && !self.last_track_key.is_empty();
			self.transition = if animate {
				previous.map(|from| TrackTransition {
					from,
					cover: previous_cover,
					accent: previous_accent,
					start: now,
				})
			} else {
				None
			};
			self.last_track_key = track_key;
			self.seek_hold = None;
			if self.settings.start_expanded {
				self.pinned = true;
			}
		}

		let (cover_tex, artwork_accent) = self.ensure_cover_texture(ctx, &track);
		let raw_accent = match self.settings.accent_source {
			AccentSource::AlbumArt => artwork_accent,
			AccentSource::Theme => palette.accent,
		};
		let accent = match self.smoothed_accent {
			Some(prev) if motion::on(ctx, motion::Fx::Pages) => {
				let next = design::mix(prev, raw_accent, 0.14);
				self.smoothed_accent = Some(next);
				next
			}
			_ => {
				self.smoothed_accent = Some(raw_accent);
				raw_accent
			}
		};

		let screen = ctx.content_rect();
		let top_y = if uses_native_title_bar { 8.0 } else { 4.0 };
		let id = Id::unique("spotify-dynamic-island");

		// Measure ideal compact width from track title + artist.
		let compact_label = compact_title_text(&track);
		let font_compact_title = FontId::new(11.5, design::semibold_family(ctx));
		let font_compact_artist = FontId::new(11.0, egui::FontFamily::Proportional);
		let measured_text_w = ctx.fonts_mut(|fonts| {
			let title_w = fonts
				.layout_no_wrap(
					compact_label.0.clone(),
					font_compact_title.clone(),
					palette.text_strong,
				)
				.size()
				.x;
			let artist_w = if compact_label.1.is_empty() {
				0.0
			} else {
				fonts
					.layout_no_wrap(
						format!(" · {}", compact_label.1),
						font_compact_artist.clone(),
						palette.text_strong,
					)
					.size()
					.x
			};
			title_w + artist_w
		});

		let (compact_w, expanded_w) = morph_widths(screen.width(), measured_text_w);

		// Determine hover/pin expansion using last frame's rect so hovering anywhere
		// over the morphing capsule holds it open smoothly without jitter.
		let last_rect = ctx.data(|d| d.get_temp::<Rect>(id.with("rect")));
		let pointer_pos = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
		let pointer_in_hot = pointer_pos
			.is_some_and(|p| last_rect.is_some_and(|r| r.expand2(vec2(8.0, 6.0)).contains(p)));
		let primary_clicked_outside = self.pinned
			&& ctx.input(|i| i.pointer.primary_clicked())
			&& pointer_pos.is_some_and(|p| last_rect.is_none_or(|r| !r.contains(p)));
		if primary_clicked_outside {
			self.pinned = false;
		}
		if pointer_in_hot || self.dragging_seek {
			self.last_hovered_at = Some(now);
		}
		let in_grace = self
			.last_hovered_at
			.is_some_and(|t| now - t < HOVER_GRACE_SECS);
		let want_expanded =
			!track.is_ad && (self.pinned || pointer_in_hot || self.dragging_seek || in_grace);

		// Schedule a one-shot repaint when the hover grace window expires so the pill
		// reliably collapses even if the cursor leaves and stops moving.
		if !pointer_in_hot
			&& !self.pinned
			&& !self.dragging_seek
			&& let Some(t) = self.last_hovered_at
		{
			let remain = HOVER_GRACE_SECS - (now - t);
			if remain > 0.0 {
				ctx.request_repaint_after(Duration::from_secs_f64(remain + 0.015));
			}
		}

		let target_w = if want_expanded { expanded_w } else { compact_w };
		let lyrics_h = crate::spotify_lyrics::island_extra_height(ctx);
		let target_h = if want_expanded {
			EXPANDED_HEIGHT + lyrics_h
		} else {
			COMPACT_HEIGHT
		};
		let target_expand = if want_expanded { 100.0 } else { 0.0 };

		// Entrance pop when first appearing; the id remembers a gap so a later track re-pops.
		let appear = motion::appear(ctx, motion::Fx::Popups, id.with("appear"), 1.6);

		// `motion::spring` re-seeds itself when it has not been read for a while, which is
		// exactly what an idle island does. Prime each spring with the value last painted so
		// hovering a paused island after an idle second still expands instead of snapping.
		let morph_id = id.with("morph-state");
		if let Some(previous) = ctx.data(|data| data.get_temp::<MorphState>(morph_id))
			&& (previous.target_w != target_w
				|| previous.target_h != target_h
				|| previous.target_expand != target_expand)
		{
			let _ = motion::spring(ctx, motion::Fx::Popups, id.with("w"), previous.w, 0.27);
			let _ = motion::spring(ctx, motion::Fx::Popups, id.with("h"), previous.h, 0.27);
			let _ = motion::spring(
				ctx,
				motion::Fx::Popups,
				id.with("expand"),
				previous.expand * 100.0,
				0.25,
			);
			// The primed springs do not move on this frame, so ask for the frame that starts
			// the morph even when the island is otherwise idle.
			ctx.request_repaint();
		}

		let cur_w = motion::spring(ctx, motion::Fx::Popups, id.with("w"), target_w, 0.27)
			.clamp(120.0, expanded_w + 24.0);
		let cur_h = motion::spring(ctx, motion::Fx::Popups, id.with("h"), target_h, 0.27)
			.clamp(COMPACT_HEIGHT * 0.85, EXPANDED_HEIGHT + lyrics_h + 14.0);
		let expand_t = (motion::spring(
			ctx,
			motion::Fx::Popups,
			id.with("expand"),
			target_expand,
			0.25,
		) / 100.0)
			.clamp(0.0, 1.0);
		ctx.data_mut(|data| {
			data.insert_temp(
				morph_id,
				MorphState {
					w: cur_w,
					h: cur_h,
					expand: expand_t,
					target_w,
					target_h,
					target_expand,
				},
			);
		});

		let center_x = screen.center().x;
		let drop_offset = (1.0 - appear) * -10.0;
		let island_rect = Rect::from_min_size(
			pos2(
				(center_x - cur_w * 0.5).round(),
				(top_y + drop_offset).round(),
			),
			vec2(cur_w, cur_h),
		);
		ctx.data_mut(|d| d.insert_temp(id.with("rect"), island_rect));

		let corner_radius = morph_corner_radius(cur_h, expand_t);
		let mut emitted: Option<SpotifyCommand> = None;

		// Resolve the outgoing track for the crossfade without holding a borrow on `self`
		// while `paint_expanded_contents` needs it mutably inside the area closure.
		let transition_paint = self.transition.as_ref().and_then(|transition| {
			let duration = f64::from(motion::duration(ctx, motion::Fx::Pages, 0.36));
			if duration <= 0.0 {
				return None;
			}
			let t = ((now - transition.start) / duration).clamp(0.0, 1.0) as f32;
			(t < 1.0).then(|| TransitionPaint {
				from: transition.from.clone(),
				cover: transition.cover.as_ref().map(TextureHandle::id),
				accent: transition.accent,
				eased: motion::expo_out(t),
			})
		});
		let incoming_reveal = transition_paint
			.as_ref()
			.map_or_else(TrackReveal::default, |transition| {
				TrackReveal::new(transition.eased, 10.0 * (1.0 - transition.eased))
			});
		let outgoing_reveal = transition_paint
			.as_ref()
			.map_or_else(TrackReveal::default, |transition| {
				TrackReveal::new(1.0 - transition.eased, -10.0 * transition.eased)
			});
		let solid = self.settings.background == BackgroundStyle::Solid;

		let area_resp = egui::Area::new(id)
			.order(Order::Foreground)
			.fixed_pos(island_rect.min)
			.interactable(true)
			.show(ctx, |ui| {
				ui.set_clip_rect(island_rect.expand(32.0));
				ui.set_min_size(island_rect.size());
				ui.set_max_size(island_rect.size());
				ui.multiply_opacity(appear);

				let (rect, bg_resp) = ui.allocate_exact_size(island_rect.size(), Sense::click());
				let painter = ui.painter();

				// 1. Capsule surface: the active theme's card, frosted or solid.
				paint_island_shell(
					painter,
					rect,
					corner_radius,
					accent,
					expand_t,
					ui.visuals().dark_mode,
					palette,
					solid,
				);

				// Clip inner content cleanly to the morphing capsule bounds.
				let clipped = painter.with_clip_rect(rect.shrink(1.0));

				// 2. Ambient artwork glow behind album art.
				let glow_center = pos2(
					rect.left() + egui::lerp(18.0..=40.0, expand_t),
					rect.top() + egui::lerp(rect.height() * 0.5..=38.0, expand_t),
				);
				let glow_radius = egui::lerp(20.0..=52.0, expand_t);
				let glow_alpha =
					egui::lerp(0.11..=0.19, expand_t) * if track.playing { 1.0 } else { 0.55 };
				clipped.circle_filled(glow_center, glow_radius, accent.gamma_multiply(glow_alpha));
				clipped.circle_filled(
					glow_center,
					glow_radius * 0.55,
					accent.gamma_multiply(glow_alpha * 0.75),
				);

				// 3. Compact pill content (fades out cleanly during first 42% of morph).
				let compact_alpha = (1.0 - expand_t * 2.4).clamp(0.0, 1.0);
				if compact_alpha > 0.01 {
					if let Some(transition) = transition_paint.as_ref().filter(|_| expand_t < 0.35)
					{
						paint_track_ghost(
							ctx,
							&clipped,
							rect,
							&transition.from,
							transition.cover,
							transition.accent,
							compact_alpha,
							palette,
							outgoing_reveal,
							false,
						);
					}
					paint_compact_contents(
						ctx,
						&clipped,
						rect,
						&track,
						cover_tex,
						accent,
						compact_alpha,
						now,
						palette,
						incoming_reveal,
					);
				}

				// 4. Expanded card content (fades & settles in cleanly over 35..100% of morph).
				let expanded_alpha = ((expand_t - 0.34) / 0.66).clamp(0.0, 1.0);
				if expanded_alpha > 0.01 && !track.is_ad {
					if let Some(transition) = transition_paint.as_ref().filter(|_| expand_t >= 0.35)
					{
						paint_track_ghost(
							ctx,
							&clipped,
							rect,
							&transition.from,
							transition.cover,
							transition.accent,
							expanded_alpha,
							palette,
							outgoing_reveal,
							true,
						);
					}
					if let Some(cmd) = self.paint_expanded_contents(
						ui,
						&clipped,
						rect,
						&track,
						cover_tex,
						accent,
						expanded_alpha,
						now,
						now_instant,
						palette,
						incoming_reveal,
					) {
						emitted = Some(cmd);
					}
				}

				// Clicking the compact pill pins it expanded; clicking non-button background
				// while pinned unpins it back to compact.
				if bg_resp.clicked() && !track.is_ad {
					self.pinned = !self.pinned;
					if self.pinned {
						self.last_hovered_at = Some(now);
					} else {
						self.last_hovered_at = None;
					}
				}
			});

		let _ = area_resp;
		self.last_shown_track = Some(track.clone());
		let transition_finished = self.transition.as_ref().is_some_and(|transition| {
			let duration = f64::from(motion::duration(ctx, motion::Fx::Pages, 0.36));
			duration <= 0.0 || now - transition.start >= duration
		});
		if transition_finished {
			self.transition = None;
		}
		if transition_paint.is_some() {
			// A paused island still has to finish the track crossfade on its own repaints.
			ctx.request_repaint();
		}
		if let Some(cmd) = emitted {
			self.emit_command(cmd, now_instant);
			ctx.request_repaint();
		}

		// Modest repaint cadence while playing; ZERO continuous repaints when paused & settled!
		if track.playing {
			if motion::on(ctx, motion::Fx::Hover) {
				ctx.request_repaint_after(Duration::from_millis(66));
			} else {
				ctx.request_repaint_after(Duration::from_millis(500));
			}
		}
	}

	#[allow(clippy::too_many_arguments)]
	fn paint_expanded_contents(
		&mut self,
		ui: &egui::Ui,
		clipped: &egui::Painter,
		rect: Rect,
		track: &SpotifyTrack,
		cover_tex: Option<egui::TextureId>,
		accent: Color32,
		alpha: f32,
		now: f64,
		now_instant: Instant,
		palette: design::Palette,
		reveal: TrackReveal,
	) -> Option<SpotifyCommand> {
		let ctx = ui.ctx();
		let mut cmd: Option<SpotifyCommand> = None;
		let content_alpha = alpha * reveal.alpha;
		let slide_y = if motion::on(ctx, motion::Fx::Popups) {
			(1.0 - alpha) * 6.0
		} else {
			0.0
		};

		// --- Top Row: 56x56 Album Art + Title / Artist / Album + Equalizer / Pin ---
		let cover_size = 56.0;
		let cover_rect = Rect::from_min_size(
			pos2(
				rect.left() + 12.0 + reveal.offset,
				rect.top() + 10.0 + slide_y,
			),
			Vec2::splat(cover_size),
		);
		paint_album_art(
			clipped,
			cover_rect,
			11.0,
			cover_tex,
			accent,
			content_alpha,
			true,
			palette,
		);

		// Top-right mini equalizer or pin indicator button.
		let pin_rect = Rect::from_min_size(
			pos2(rect.right() - 32.0, rect.top() + 10.0 + slide_y),
			vec2(22.0, 20.0),
		);
		let pin_resp = if alpha > 0.6 {
			Some(ui.interact(pin_rect, Id::unique("spotify-island-pin"), Sense::click()))
		} else {
			None
		};
		let pin_hovered = pin_resp.as_ref().is_some_and(|r| r.hovered());
		if pin_hovered || self.pinned {
			clipped.rect_filled(
				pin_rect,
				7.0,
				palette
					.hover
					.gamma_multiply(alpha * if pin_hovered { 1.0 } else { 0.6 }),
			);
		}
		if self.pinned && pin_hovered {
			icons::paint(
				clipped,
				icons::Icon::Close,
				pin_rect.shrink(5.0),
				palette.text.gamma_multiply(alpha),
			);
		} else if track.playing {
			paint_equalizer(ctx, clipped, pin_rect.center(), accent, alpha, now, true);
		} else {
			icons::paint(
				clipped,
				icons::Icon::Spotify,
				pin_rect.shrink(3.5),
				accent.gamma_multiply(0.85 * alpha),
			);
		}
		if let Some(resp) = pin_resp {
			let resp = resp.on_hover_text(crate::i18n::translate(if self.pinned {
				"spotify-island-collapse-dynamic-island"
			} else {
				"spotify-island-pin-dynamic-island-open"
			}));
			if resp.clicked() {
				self.pinned = !self.pinned;
				if !self.pinned {
					self.last_hovered_at = None;
				}
			}
		}

		// Metadata stack beside artwork.
		let text_left = cover_rect.right() + 11.0;
		let text_right = pin_rect.left() - 6.0;
		let text_w = (text_right - text_left).max(40.0);

		let title_font = FontId::new(13.5, design::semibold_family(ctx));
		let artist_font = FontId::new(11.5, design::medium_family(ctx));
		let album_font = FontId::new(10.5, egui::FontFamily::Proportional);

		let title_galley = layout_ellipsized(
			clipped,
			&track.title,
			title_font,
			palette.text_strong.gamma_multiply(content_alpha),
			text_w,
		);
		clipped.galley(
			pos2(text_left, cover_rect.top() + 2.0),
			title_galley,
			palette.text_strong,
		);

		let artist_text = if track.artist.trim().is_empty() {
			"Spotify"
		} else {
			track.artist.trim()
		};
		let artist_galley = layout_ellipsized(
			clipped,
			artist_text,
			artist_font,
			palette.text.gamma_multiply(content_alpha),
			text_w,
		);
		clipped.galley(
			pos2(text_left, cover_rect.top() + 21.0),
			artist_galley,
			palette.text,
		);

		if !track.album.trim().is_empty() {
			let album_galley = layout_ellipsized(
				clipped,
				track.album.trim(),
				album_font,
				palette.muted.gamma_multiply(content_alpha),
				text_w,
			);
			clipped.galley(
				pos2(text_left, cover_rect.top() + 38.0),
				album_galley,
				palette.muted,
			);
		}

		// --- Middle Row: Interactive Seekable Progress Bar ---
		let seek_y = rect.top() + 76.0 + slide_y * 0.6;
		let time_font = FontId::monospace(10.0);
		let time_color = palette.muted.gamma_multiply(alpha);

		let bar_left = rect.left() + 46.0;
		let bar_right = rect.right() - 46.0;
		let bar_w = (bar_right - bar_left).max(40.0);
		let bar_hit_rect = Rect::from_min_max(
			pos2(bar_left - 4.0, seek_y - 7.0),
			pos2(bar_right + 4.0, seek_y + 7.0),
		);

		let can_seek = track.can_seek && track.duration_ms > 0 && alpha > 0.55;
		let mut seek_hovered = false;
		if can_seek {
			let seek_resp = ui.interact(
				bar_hit_rect,
				Id::unique("spotify-island-seek"),
				Sense::click_and_drag(),
			);
			seek_hovered = seek_resp.hovered() || self.dragging_seek;
			if seek_resp.hovered() || seek_resp.dragged() {
				ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
			}
			if seek_resp.drag_started() || seek_resp.dragged() {
				if let Some(pos) = seek_resp.interact_pointer_pos() {
					self.dragging_seek = true;
					self.drag_progress = clamp_progress((pos.x - bar_left) / bar_w);
				}
			} else if seek_resp.drag_stopped() && self.dragging_seek {
				self.dragging_seek = false;
				let seek_ms = seek_target(self.drag_progress, track.duration_ms);
				self.seek_hold = Some((self.drag_progress, now + SEEK_HOLD_SECS));
				cmd = Some(SpotifyCommand::Seek(seek_ms));
			} else if seek_resp.clicked()
				&& let Some(pos) = seek_resp.interact_pointer_pos()
			{
				let target = clamp_progress((pos.x - bar_left) / bar_w);
				let seek_ms = seek_target(target, track.duration_ms);
				self.seek_hold = Some((target, now + SEEK_HOLD_SECS));
				cmd = Some(SpotifyCommand::Seek(seek_ms));
			}
		} else if self.dragging_seek && !ctx.input(|i| i.pointer.primary_down()) {
			self.dragging_seek = false;
		}

		// Clear expired optimistic seek hold.
		if let Some((_, until)) = self.seek_hold
			&& now >= until
		{
			self.seek_hold = None;
		}

		let target_progress = if self.dragging_seek {
			self.drag_progress
		} else if let Some((held, _)) = self.seek_hold {
			held
		} else {
			track.progress(now_instant)
		};
		// Spring the bar to its new value so a seek glides instead of jumping; the time
		// readout below stays on the exact target. A new track starts a fresh spring.
		let progress_id = Id::unique("spotify-island-progress")
			.with(track.title.as_str())
			.with(track.artist.as_str());
		let progress_state_id = progress_id.with("shown");
		let shown_progress = if self.dragging_seek {
			target_progress
		} else {
			// Prime a spring that was idle before this seek, exactly as the capsule morph
			// does, so a paused island still glides instead of snapping.
			if let Some((shown, at)) =
				ctx.data(|data| data.get_temp::<(f32, f64)>(progress_state_id))
				&& now - at > 0.25
			{
				let _ = motion::spring(ctx, motion::Fx::Highlights, progress_id, shown, 0.22);
				ctx.request_repaint();
			}
			motion::spring(
				ctx,
				motion::Fx::Highlights,
				progress_id,
				target_progress,
				0.22,
			)
			.clamp(0.0, 1.0)
		};
		ctx.data_mut(|data| data.insert_temp(progress_state_id, (shown_progress, now)));

		let shown_ms = if self.dragging_seek || self.seek_hold.is_some() {
			seek_target(target_progress, track.duration_ms)
		} else {
			track.interpolated_position_ms(now_instant)
		};

		// Elapsed on the left, time remaining on the right (as the reference pill does).
		let elapsed_str = format_duration_ms(shown_ms);
		let remaining_str = format!(
			"-{}",
			format_duration_ms(track.duration_ms.saturating_sub(shown_ms))
		);
		clipped.text(
			pos2(bar_left - 6.0, seek_y),
			Align2::RIGHT_CENTER,
			elapsed_str,
			time_font.clone(),
			time_color,
		);
		clipped.text(
			pos2(bar_right + 6.0, seek_y),
			Align2::LEFT_CENTER,
			remaining_str,
			time_font,
			time_color,
		);

		// Seek bar track, fill, and hover thumb.
		let seek_hover_k = motion::state(
			ui,
			motion::Fx::Hover,
			Id::unique("spotify-island-seek-hover"),
			seek_hovered,
			0.18,
		);
		let track_h = 3.0 + 2.0 * seek_hover_k.clamp(0.0, 1.0);
		let track_rect = Rect::from_min_max(
			pos2(bar_left, seek_y - track_h * 0.5),
			pos2(bar_right, seek_y + track_h * 0.5),
		);
		clipped.rect_filled(
			track_rect,
			track_h * 0.5,
			palette.border.gamma_multiply(alpha),
		);
		let fill_w =
			(bar_w * shown_progress).max(if shown_progress > 0.001 { track_h } else { 0.0 });
		if fill_w > 0.0 {
			let fill_rect = Rect::from_min_max(
				track_rect.min,
				pos2((bar_left + fill_w).min(bar_right), track_rect.max.y),
			);
			let fill_color = if self.dragging_seek || seek_hovered {
				accent
			} else {
				palette.text_strong
			};
			clipped.rect_filled(fill_rect, track_h * 0.5, fill_color.gamma_multiply(alpha));
		}
		if seek_hover_k > 0.03 {
			let thumb_x = (bar_left + bar_w * shown_progress).clamp(bar_left, bar_right);
			let thumb_center = pos2(thumb_x, seek_y);
			let r = 5.0 * seek_hover_k.clamp(0.0, 1.0);
			clipped.circle_filled(
				thumb_center,
				r + 2.5,
				accent.gamma_multiply(0.28 * seek_hover_k * alpha),
			);
			clipped.circle_filled(thumb_center, r, palette.text_strong.gamma_multiply(alpha));
		}

		// --- Bottom Row: Tactile Spring-Animated Transport Controls ---
		let ctrl_y = rect.top() + 97.5 + slide_y * 0.4;
		let center_x = rect.center().x;

		// Previous button.
		let prev_rect = Rect::from_center_size(pos2(center_x - 46.0, ctrl_y), vec2(32.0, 24.0));
		if let Some(prev_clicked) = paint_transport_button(
			ui,
			clipped,
			Id::unique("spotify-island-prev"),
			prev_rect,
			alpha,
			&crate::i18n::translate("spotify-island-previous-track"),
			palette,
			|p, r, s, a| {
				paint_skip_icon(
					p,
					r.center(),
					10.0 * s,
					false,
					palette.text.gamma_multiply(a),
				)
			},
		) && prev_clicked
		{
			cmd = Some(SpotifyCommand::Previous);
		}

		// Prominent Play / Pause pill button with smooth morph.
		let play_rect = Rect::from_center_size(pos2(center_x, ctrl_y), vec2(44.0, 24.0));
		let play_morph = motion::state(
			ui,
			motion::Fx::Hover,
			Id::unique("spotify-island-play-morph"),
			track.playing,
			0.20,
		);
		let play_resp = if alpha > 0.55 {
			Some(ui.interact(play_rect, Id::unique("spotify-island-play"), Sense::click()))
		} else {
			None
		};
		let play_hovered = play_resp.as_ref().is_some_and(|r| r.hovered());
		let play_press = play_resp
			.as_ref()
			.map_or(0.0, |r| motion::press(ui, motion::Fx::Hover, r));
		if play_hovered {
			ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
		}
		let play_hover_k = motion::state(
			ui,
			motion::Fx::Hover,
			Id::unique("spotify-island-play-hover"),
			play_hovered,
			0.18,
		);
		let play_scale = (1.0 + 0.05 * play_hover_k) * (1.0 - 0.08 * play_press);
		let scaled_play = Rect::from_center_size(play_rect.center(), play_rect.size() * play_scale);
		let pill_fill = design::mix(palette.text_strong, accent, 0.25 + 0.35 * play_hover_k);
		if play_hover_k > 0.02 {
			clipped.rect_filled(
				scaled_play.expand(2.5),
				14.5,
				accent.gamma_multiply(0.26 * play_hover_k * alpha),
			);
		}
		clipped.rect_filled(
			scaled_play,
			scaled_play.height() * 0.5,
			pill_fill.gamma_multiply(alpha),
		);
		paint_play_pause_glyph(
			clipped,
			scaled_play.center(),
			10.5 * play_scale,
			play_morph,
			design::ink_on_fill(pill_fill).gamma_multiply(alpha),
		);
		if let Some(resp) = play_resp {
			let resp = resp.on_hover_text(crate::i18n::translate(if track.playing {
				"spotify-island-pause"
			} else {
				"spotify-island-play"
			}));
			if resp.clicked() {
				cmd = Some(SpotifyCommand::TogglePlayPause);
			}
		}

		// Next button.
		let next_rect = Rect::from_center_size(pos2(center_x + 46.0, ctrl_y), vec2(32.0, 24.0));
		if let Some(next_clicked) = paint_transport_button(
			ui,
			clipped,
			Id::unique("spotify-island-next"),
			next_rect,
			alpha,
			&crate::i18n::translate("spotify-island-next-track"),
			palette,
			|p, r, s, a| {
				paint_skip_icon(
					p,
					r.center(),
					10.0 * s,
					true,
					palette.text.gamma_multiply(a),
				)
			},
		) && next_clicked
		{
			cmd = Some(SpotifyCommand::Next);
		}

		// --- Bottom Row: Shuffle, Volume and Repeat ---
		let option_y = rect.top() + 124.5 + slide_y * 0.3;
		// Shuffle and repeat sit at the row's ends; the volume slider fills between them.
		let shuffle_rect =
			Rect::from_center_size(pos2(rect.left() + 21.0, option_y), vec2(24.0, 20.0));
		let shuffle_tooltip = crate::i18n::translate("spotify-island-shuffle");
		if let Some(clicked) = paint_option_button(
			ui,
			clipped,
			Id::unique("spotify-island-shuffle"),
			shuffle_rect,
			alpha,
			self.shuffle,
			accent,
			&shuffle_tooltip,
			palette,
			paint_shuffle_icon,
		) && clicked
		{
			cmd = Some(SpotifyCommand::SetShuffle(!self.shuffle));
		}

		let repeat = self.repeat;
		let repeat_rect =
			Rect::from_center_size(pos2(rect.right() - 21.0, option_y), vec2(24.0, 20.0));
		let repeat_tooltip = crate::i18n::translate(repeat.key());
		if let Some(clicked) = paint_option_button(
			ui,
			clipped,
			Id::unique("spotify-island-repeat"),
			repeat_rect,
			alpha,
			repeat != RepeatMode::Off,
			accent,
			&repeat_tooltip,
			palette,
			|painter, inner, color| {
				paint_repeat_icon(painter, inner, color, repeat == RepeatMode::One);
			},
		) && clicked
		{
			cmd = Some(SpotifyCommand::SetRepeat(repeat.next()));
		}

		if let Some(volume) = paint_volume_slider(
			ui,
			clipped,
			rect,
			option_y,
			&mut self.volume,
			alpha,
			accent,
			palette,
		) {
			cmd = Some(SpotifyCommand::SetVolume(volume));
		}

		let lyrics_h = crate::spotify_lyrics::island_extra_height(ctx);
		if lyrics_h > 0.0 {
			let top = rect.top() + EXPANDED_HEIGHT - 2.0;
			let lyrics_rect = Rect::from_min_max(
				egui::pos2(rect.left() + 12.0, top),
				egui::pos2(rect.right() - 12.0, top + lyrics_h),
			);
			crate::spotify_lyrics::paint_in_island(
				ctx,
				clipped,
				lyrics_rect,
				track,
				accent,
				content_alpha,
			);
		}

		cmd
	}

	/// Sleek compact status pill shown when no music is playing but a live call or
	/// update download is active.
	fn show_status_pill(
		&mut self,
		ctx: &egui::Context,
		uses_native_title_bar: bool,
		hint: &StatusHint,
	) {
		let screen = ctx.content_rect();
		let top_y = if uses_native_title_bar { 8.0 } else { 5.0 };
		let palette = design::palette_for(ctx);
		let solid = self.settings.background == BackgroundStyle::Solid;
		let (dot_color, text, animate_pulse) = match hint {
			StatusHint::VoiceCall(name) => (
				palette.positive,
				crate::i18n::translate_args(
					"spotify-island-status-pill-voice",
					&[("name", name.as_str())],
				),
				true,
			),
			StatusHint::UpdateBusy(label) => (palette.link, label.clone(), true),
		};

		let font = FontId::new(11.5, design::medium_family(ctx));
		let text_w = ctx.fonts_mut(|fonts| {
			fonts
				.layout_no_wrap(text.clone(), font.clone(), palette.text_strong)
				.size()
				.x
		});
		let max_safe = (screen.width() - 320.0).clamp(STATUS_PILL_MIN_WIDTH, STATUS_PILL_MAX_WIDTH);
		let width = (text_w + 34.0).clamp(STATUS_PILL_MIN_WIDTH, max_safe);
		let rect = Rect::from_min_size(
			pos2((screen.center().x - width * 0.5).round(), top_y),
			vec2(width, STATUS_PILL_HEIGHT),
		);
		let id = Id::unique("spotify-island-status-pill");
		let now = ctx.input(|i| i.time);

		egui::Area::new(id)
			.order(Order::Foreground)
			.fixed_pos(rect.min)
			.interactable(false)
			.show(ctx, |ui| {
				ui.set_min_size(rect.size());
				let (r, _) = ui.allocate_exact_size(rect.size(), Sense::hover());
				let painter = ui.painter();
				paint_island_shell(
					painter,
					r,
					r.height() * 0.5,
					palette.accent,
					0.0,
					ui.visuals().dark_mode,
					palette,
					solid,
				);
				let dot_center = pos2(r.left() + 13.0, r.center().y);
				if animate_pulse && motion::on(ctx, motion::Fx::Hover) {
					let pulse = ((now * 2.6).sin() * 0.5 + 0.5) as f32;
					painter.circle_filled(
						dot_center,
						4.0 + pulse * 3.0,
						dot_color.gamma_multiply(0.30 * (1.0 - pulse)),
					);
				}
				painter.circle_filled(dot_center, 3.5, dot_color);
				let avail = (r.width() - 30.0).max(24.0);
				let galley = layout_ellipsized(painter, &text, font, palette.text_strong, avail);
				painter.galley(
					pos2(r.left() + 23.0, r.center().y - galley.size().y * 0.5),
					galley,
					palette.text_strong,
				);
			});

		if animate_pulse && motion::on(ctx, motion::Fx::Hover) {
			ctx.request_repaint_after(Duration::from_millis(120));
		}
	}
}

/// Computes `(compact_width, expanded_width)` clamped safely away from window controls.
pub(crate) fn morph_widths(viewport_width: f32, measured_text_w: f32) -> (f32, f32) {
	// Keep generous clearance on both sides for window controls and nav buttons.
	let safe_expanded_max = (viewport_width - 296.0).clamp(220.0, EXPANDED_WIDTH);
	let safe_compact_max = (viewport_width - 316.0).clamp(COMPACT_MIN_WIDTH, COMPACT_MAX_WIDTH);
	// Compact layout: 8px pad + 20px art + 7px gap + text + 8px gap + 16px eq + 10px pad = 69px chrome.
	let compact = (measured_text_w + 69.0).clamp(COMPACT_MIN_WIDTH, safe_compact_max);
	let expanded = EXPANDED_WIDTH.min(safe_expanded_max).max(compact);
	(compact, expanded)
}

/// Computes the smoothly morphing corner radius from full capsule (`h / 2`) to expanded card (`22px`).
pub(crate) fn morph_corner_radius(height: f32, expand_t: f32) -> f32 {
	let pill_r = height * 0.5;
	let card_r = 22.0_f32.min(height * 0.45);
	egui::lerp(pill_r..=card_r, expand_t.clamp(0.0, 1.0))
}

/// Clamps normalized progress into `0.0..=1.0`, guarding NaN/Inf.
pub(crate) fn clamp_progress(value: f32) -> f32 {
	if value.is_finite() {
		value.clamp(0.0, 1.0)
	} else {
		0.0
	}
}

/// Maps a click or drag at `fraction` of the progress bar to a seek target in milliseconds.
/// Out-of-range and non-finite fractions clamp to the bar's ends; an unknown duration seeks
/// to zero.
pub(crate) fn seek_fraction_to_ms(fraction: f32, duration_ms: u64) -> i64 {
	let duration = duration_ms.min(i64::MAX as u64) as f64;
	let ms = (f64::from(clamp_progress(fraction)) * duration).round();
	ms as i64
}

/// [`seek_fraction_to_ms`] as a non-negative command target.
fn seek_target(fraction: f32, duration_ms: u64) -> u64 {
	u64::try_from(seek_fraction_to_ms(fraction, duration_ms)).unwrap_or(0)
}

/// The whole percentage for a volume slider fraction, clamped to `0..=100`.
pub(crate) fn volume_from_fraction(fraction: f32) -> u8 {
	(clamp_progress(fraction) * 100.0).round() as u8
}

/// Formats milliseconds as `m:ss` (or `h:mm:ss` for tracks >= 1 hour).
pub(crate) fn format_duration_ms(ms: u64) -> String {
	let total_secs = ms / 1000;
	let hours = total_secs / 3600;
	let mins = (total_secs % 3600) / 60;
	let secs = total_secs % 60;
	if hours > 0 {
		format!("{hours}:{mins:02}:{secs:02}")
	} else {
		format!("{mins}:{secs:02}")
	}
}

fn compact_title_text(track: &SpotifyTrack) -> (String, String) {
	if track.is_ad {
		return (
			crate::i18n::translate("spotify-island-ad-playing"),
			"Spotify".to_owned(),
		);
	}
	let title = track.title.trim().to_owned();
	let artist = track.artist.trim().to_owned();
	(title, artist)
}

/// Localized label for new island text. Falls back to the English copy until the catalogs
/// carry the key, so an untranslated build still reads cleanly.
pub(crate) fn text(key: &str, english: &str) -> String {
	let translated = crate::i18n::translate_if_key(key);
	if translated == key {
		english.to_owned()
	} else {
		translated
	}
}

#[allow(clippy::too_many_arguments)]
fn paint_island_shell(
	painter: &egui::Painter,
	rect: Rect,
	radius: f32,
	accent: Color32,
	expand_t: f32,
	dark: bool,
	palette: design::Palette,
	solid: bool,
) {
	// The capsule is the theme's card surface, gently tinted by the active accent.
	let glass = !solid && design::liquid_glass();
	let tinted = design::mix(palette.raised, accent, 0.07 + 0.05 * expand_t);
	let fill = if solid {
		tinted
	} else if glass {
		design::glass_overlay_fill(dark, tinted, 230, 236)
	} else {
		design::glass_overlay_fill(dark, tinted, 248, 248)
	};

	let shadow = Shadow {
		offset: [0, egui::lerp(4.0..=11.0, expand_t).round() as i8],
		blur: egui::lerp(14.0..=28.0, expand_t).round() as u8,
		spread: 0,
		color: Color32::from_black_alpha(egui::lerp(88.0..=145.0, expand_t).round() as u8),
	};
	painter.add(shadow.as_shape(rect, CornerRadius::same(radius.round() as u8)));

	let border_color = if glass {
		design::glass_border(dark)
	} else {
		palette.border
	};

	painter.rect(
		rect,
		radius,
		fill,
		Stroke::new(1.0, border_color),
		StrokeKind::Inside,
	);

	// Subtle top specular highlight in Liquid Glass (and a theme hairline in solid themes).
	if glass {
		design::paint_specular_top_edge(painter, rect, radius, dark);
	} else if rect.width() > radius * 2.0 + 6.0 {
		painter.line_segment(
			[
				pos2(rect.left() + radius, rect.top() + 1.0),
				pos2(rect.right() - radius, rect.top() + 1.0),
			],
			Stroke::new(1.0, palette.border.gamma_multiply(0.7)),
		);
	}
}

#[allow(clippy::too_many_arguments)]
fn paint_compact_contents(
	ctx: &egui::Context,
	painter: &egui::Painter,
	rect: Rect,
	track: &SpotifyTrack,
	cover_tex: Option<egui::TextureId>,
	accent: Color32,
	alpha: f32,
	now: f64,
	palette: design::Palette,
	reveal: TrackReveal,
) {
	let content_alpha = alpha * reveal.alpha;
	let cy = rect.center().y;
	let art_size = 20.0;
	let art_rect = Rect::from_min_size(
		pos2(rect.left() + 6.0 + reveal.offset, cy - art_size * 0.5),
		Vec2::splat(art_size),
	);
	if track.playing {
		painter.circle_filled(
			art_rect.center(),
			art_size * 0.62,
			accent.gamma_multiply(0.24 * content_alpha),
		);
	}
	paint_album_art(
		painter,
		art_rect,
		6.0,
		cover_tex,
		accent,
		content_alpha,
		false,
		palette,
	);

	let eq_center = pos2(rect.right() - 14.0, cy);
	if track.playing && !track.is_ad {
		paint_equalizer(ctx, painter, eq_center, accent, alpha, now, false);
	} else if track.is_ad {
		painter.circle_filled(eq_center, 3.0, accent.gamma_multiply(0.8 * alpha));
	} else {
		// Calm paused bars.
		let bar_col = palette.muted.gamma_multiply(alpha);
		painter.rect_filled(
			Rect::from_center_size(pos2(eq_center.x - 2.2, cy), vec2(2.2, 8.0)),
			1.0,
			bar_col,
		);
		painter.rect_filled(
			Rect::from_center_size(pos2(eq_center.x + 2.2, cy), vec2(2.2, 8.0)),
			1.0,
			bar_col,
		);
	}

	let text_left = art_rect.right() + 7.0;
	let text_right = eq_center.x - 10.0;
	let avail_w = (text_right - text_left).max(20.0);

	let (title, artist) = compact_title_text(track);
	let title_font = FontId::new(11.5, design::semibold_family(ctx));
	let artist_font = FontId::new(11.0, egui::FontFamily::Proportional);
	let title_color = palette.text_strong.gamma_multiply(content_alpha);
	let artist_color = palette.muted.gamma_multiply(content_alpha);

	if artist.is_empty() {
		let galley = layout_ellipsized(painter, &title, title_font, title_color, avail_w);
		painter.galley(
			pos2(text_left, cy - galley.size().y * 0.5),
			galley,
			palette.text_strong,
		);
	} else {
		// Fit title + " · " + artist cleanly without overflow.
		let full_title = painter.layout_no_wrap(title.clone(), title_font.clone(), title_color);
		if full_title.size().x + 24.0 < avail_w {
			let title_y = cy - full_title.size().y * 0.5;
			let artist_x = text_left + full_title.size().x;
			painter.galley(pos2(text_left, title_y), full_title, palette.text_strong);
			let remaining = (text_right - artist_x).max(0.0);
			if remaining >= 18.0 {
				let artist_galley = layout_ellipsized(
					painter,
					&format!(" · {artist}"),
					artist_font,
					artist_color,
					remaining,
				);
				painter.galley(
					pos2(artist_x, cy - artist_galley.size().y * 0.5),
					artist_galley,
					palette.muted,
				);
			}
		} else {
			let galley = layout_ellipsized(painter, &title, title_font, title_color, avail_w);
			painter.galley(
				pos2(text_left, cy - galley.size().y * 0.5),
				galley,
				palette.text_strong,
			);
		}
	}
}

/// The previous track's artwork and metadata, sliding out during a track change.
#[allow(clippy::too_many_arguments)]
fn paint_track_ghost(
	ctx: &egui::Context,
	painter: &egui::Painter,
	rect: Rect,
	track: &SpotifyTrack,
	cover_tex: Option<egui::TextureId>,
	accent: Color32,
	alpha: f32,
	palette: design::Palette,
	reveal: TrackReveal,
	expanded: bool,
) {
	let content_alpha = alpha * reveal.alpha;
	if content_alpha <= 0.01 {
		return;
	}
	if expanded {
		let cover = Rect::from_min_size(
			pos2(rect.left() + 12.0 + reveal.offset, rect.top() + 10.0),
			Vec2::splat(56.0),
		);
		paint_album_art(
			painter,
			cover,
			11.0,
			cover_tex,
			accent,
			content_alpha,
			true,
			palette,
		);
		let text_left = cover.right() + 11.0;
		let text_right = rect.right() - 38.0;
		let text_w = (text_right - text_left).max(40.0);
		let title = layout_ellipsized(
			painter,
			&track.title,
			FontId::new(13.5, design::semibold_family(ctx)),
			palette.text_strong.gamma_multiply(content_alpha),
			text_w,
		);
		painter.galley(
			pos2(text_left, cover.top() + 2.0),
			title,
			palette.text_strong,
		);
		let artist_text = if track.artist.trim().is_empty() {
			"Spotify"
		} else {
			track.artist.trim()
		};
		let artist = layout_ellipsized(
			painter,
			artist_text,
			FontId::new(11.5, design::medium_family(ctx)),
			palette.text.gamma_multiply(content_alpha),
			text_w,
		);
		painter.galley(pos2(text_left, cover.top() + 21.0), artist, palette.text);
		if !track.album.trim().is_empty() {
			let album = layout_ellipsized(
				painter,
				track.album.trim(),
				FontId::new(10.5, egui::FontFamily::Proportional),
				palette.muted.gamma_multiply(content_alpha),
				text_w,
			);
			painter.galley(pos2(text_left, cover.top() + 38.0), album, palette.muted);
		}
	} else {
		let cy = rect.center().y;
		let art = Rect::from_min_size(
			pos2(rect.left() + 6.0 + reveal.offset, cy - 10.0),
			Vec2::splat(20.0),
		);
		paint_album_art(
			painter,
			art,
			6.0,
			cover_tex,
			accent,
			content_alpha,
			false,
			palette,
		);
		let text_left = art.right() + 7.0;
		let text_right = rect.right() - 24.0;
		let avail_w = (text_right - text_left).max(20.0);
		let (title, artist) = compact_title_text(track);
		let text = if artist.is_empty() {
			title
		} else {
			format!("{title} · {artist}")
		};
		let galley = layout_ellipsized(
			painter,
			&text,
			FontId::new(11.5, design::semibold_family(ctx)),
			palette.text_strong.gamma_multiply(content_alpha),
			avail_w,
		);
		painter.galley(
			pos2(text_left, cy - galley.size().y * 0.5),
			galley,
			palette.text_strong,
		);
	}
}

#[allow(clippy::too_many_arguments)]
fn paint_album_art(
	painter: &egui::Painter,
	rect: Rect,
	radius: f32,
	cover_tex: Option<egui::TextureId>,
	accent: Color32,
	alpha: f32,
	large: bool,
	palette: design::Palette,
) {
	if large {
		let shadow = Shadow {
			offset: [0, 4],
			blur: 12,
			spread: 0,
			color: Color32::from_black_alpha((110.0 * alpha).round() as u8),
		};
		painter.add(shadow.as_shape(rect, CornerRadius::same(radius.round() as u8)));
	}

	if let Some(tex_id) = cover_tex {
		let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
		let tint = Color32::WHITE.gamma_multiply(alpha);
		painter.add(Shape::Rect(
			RectShape::filled(rect, CornerRadius::same(radius.round() as u8), tint)
				.with_texture(tex_id, uv),
		));
		painter.rect_stroke(
			rect,
			radius,
			Stroke::new(1.0, palette.border.gamma_multiply(alpha)),
			StrokeKind::Inside,
		);
	} else {
		let bg = design::mix(palette.raised, accent, 0.28).gamma_multiply(alpha);
		painter.rect_filled(rect, radius, bg);
		painter.rect_stroke(
			rect,
			radius,
			Stroke::new(1.0, accent.gamma_multiply(0.45 * alpha)),
			StrokeKind::Inside,
		);
		icons::paint(
			painter,
			icons::Icon::Spotify,
			rect.shrink(rect.width() * 0.22),
			accent.gamma_multiply(alpha),
		);
	}
}

fn paint_equalizer(
	ctx: &egui::Context,
	painter: &egui::Painter,
	center: Pos2,
	accent: Color32,
	alpha: f32,
	now: f64,
	tall: bool,
) {
	let animated = motion::on(ctx, motion::Fx::Hover);
	let speed = f64::from(motion::speed(ctx));
	let bar_w = 2.2;
	let gap = 2.0;
	let max_h = if tall { 12.5 } else { 11.0 };
	let min_h = 3.2;
	let phases = [0.0_f64, 1.9, 3.7];
	let freqs = [6.2_f64, 7.8, 5.4];
	let static_levels = [0.55_f32, 0.92, 0.68];

	for i in 0..3 {
		let level = if animated {
			let t = now * freqs[i] * speed + phases[i];
			let wave = 0.5 + 0.34 * t.sin() + 0.16 * (t * 1.73 + 0.8).cos();
			(wave as f32).clamp(0.08, 1.0)
		} else {
			static_levels[i]
		};
		let h = min_h + (max_h - min_h) * level;
		let x = center.x + (i as f32 - 1.0) * (bar_w + gap);
		let r = Rect::from_center_size(pos2(x, center.y), vec2(bar_w, h));
		painter.rect_filled(r, bar_w * 0.5, accent.gamma_multiply(0.95 * alpha));
	}
}

#[allow(clippy::too_many_arguments)]
fn paint_transport_button(
	ui: &egui::Ui,
	clipped: &egui::Painter,
	id: Id,
	rect: Rect,
	alpha: f32,
	tooltip: &str,
	palette: design::Palette,
	draw_icon: impl FnOnce(&egui::Painter, Rect, f32, f32),
) -> Option<bool> {
	let ctx = ui.ctx();
	let resp = if alpha > 0.55 {
		Some(ui.interact(rect, id, Sense::click()))
	} else {
		None
	};
	let hovered = resp.as_ref().is_some_and(|r| r.hovered());
	let press = resp
		.as_ref()
		.map_or(0.0, |r| motion::press(ui, motion::Fx::Hover, r));
	if hovered {
		ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
	}
	let hover_k = motion::state(ui, motion::Fx::Hover, id.with("hover"), hovered, 0.18);
	let scale = (1.0 + 0.06 * hover_k) * (1.0 - 0.10 * press);
	if hover_k > 0.02 {
		clipped.rect_filled(
			rect,
			rect.height() * 0.5,
			palette.hover.gamma_multiply(hover_k * alpha),
		);
	}
	draw_icon(clipped, rect, scale, alpha);
	resp.map(|r| r.on_hover_text(tooltip).clicked())
}

/// A small on/off playback option button, dim when off and accent-lit when on.
#[allow(clippy::too_many_arguments)]
fn paint_option_button(
	ui: &egui::Ui,
	clipped: &egui::Painter,
	id: Id,
	rect: Rect,
	alpha: f32,
	active: bool,
	accent: Color32,
	tooltip: &str,
	palette: design::Palette,
	draw_icon: impl FnOnce(&egui::Painter, Rect, Color32),
) -> Option<bool> {
	let ctx = ui.ctx();
	let resp = if alpha > 0.55 {
		Some(ui.interact(rect, id, Sense::click()))
	} else {
		None
	};
	let hovered = resp.as_ref().is_some_and(|r| r.hovered());
	let press = resp
		.as_ref()
		.map_or(0.0, |r| motion::press(ui, motion::Fx::Hover, r));
	if hovered {
		ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
	}
	let hover_k = motion::state(ui, motion::Fx::Hover, id.with("hover"), hovered, 0.18);
	let scale = (1.0 + 0.05 * hover_k) * (1.0 - 0.08 * press);
	if hover_k > 0.02 {
		clipped.rect_filled(
			rect,
			rect.height() * 0.5,
			palette.hover.gamma_multiply(hover_k * alpha),
		);
	}
	if active {
		clipped.circle_filled(
			rect.center(),
			rect.height() * 0.34,
			accent.gamma_multiply(0.20 * alpha),
		);
	}
	let color = if active { accent } else { palette.text }.gamma_multiply(alpha);
	draw_icon(
		clipped,
		Rect::from_center_size(rect.center(), rect.size() * scale * 0.58),
		color,
	);
	resp.map(|r| r.on_hover_text(tooltip).clicked())
}

fn paint_shuffle_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
	let stroke = Stroke::new(1.4, color);
	let (left, right) = (rect.left(), rect.right());
	let (top, bottom) = (rect.top(), rect.bottom());
	// Two crossing arrows, the classic shuffle mark.
	painter.line_segment([pos2(left, top), pos2(right, bottom)], stroke);
	painter.line_segment([pos2(left, bottom), pos2(right, top)], stroke);
	for y in [top, bottom] {
		painter.add(Shape::convex_polygon(
			vec![
				pos2(right + 1.0, y),
				pos2(right - 3.0, y - 2.5),
				pos2(right - 3.0, y + 2.5),
			],
			color,
			Stroke::NONE,
		));
	}
}

fn paint_repeat_icon(painter: &egui::Painter, rect: Rect, color: Color32, one: bool) {
	let center = rect.center();
	let radius = rect.width().min(rect.height()) * 0.42;
	let start = -0.55_f32;
	let sweep = std::f32::consts::TAU * 0.82;
	let mut points = Vec::with_capacity(21);
	for step in 0..=20 {
		let angle = start + sweep * step as f32 / 20.0;
		points.push(pos2(
			center.x + radius * angle.cos(),
			center.y + radius * angle.sin(),
		));
	}
	painter.add(Shape::line(points, Stroke::new(1.3, color)));
	// Arrowhead at the arc's start, pointing along the sweep.
	let tip = pos2(
		center.x + radius * start.cos(),
		center.y + radius * start.sin(),
	);
	painter.add(Shape::convex_polygon(
		vec![
			pos2(tip.x - 2.6, tip.y - 1.4),
			pos2(tip.x + 2.6, tip.y - 1.4),
			pos2(tip.x, tip.y + 2.6),
		],
		color,
		Stroke::NONE,
	));
	if one {
		painter.text(
			center,
			Align2::CENTER_CENTER,
			"1",
			FontId::proportional(9.0),
			color,
		);
	}
}

/// Draws the speaker glyph and volume bar, keeping the level while dragging and returning a
/// command target once the pointer is released.
#[allow(clippy::too_many_arguments)]
fn paint_volume_slider(
	ui: &egui::Ui,
	clipped: &egui::Painter,
	rect: Rect,
	center_y: f32,
	volume: &mut u8,
	alpha: f32,
	accent: Color32,
	palette: design::Palette,
) -> Option<u8> {
	let ctx = ui.ctx();
	icons::paint(
		clipped,
		icons::Icon::Speaker,
		Rect::from_center_size(pos2(rect.left() + 42.0, center_y), Vec2::splat(13.0)),
		palette.muted.gamma_multiply(alpha),
	);
	let bar_left = rect.left() + 53.0;
	let bar_right = rect.right() - 53.0;
	let bar_w = (bar_right - bar_left).max(30.0);
	let hit = Rect::from_min_max(
		pos2(bar_left - 4.0, center_y - 8.0),
		pos2(bar_right + 4.0, center_y + 8.0),
	);
	let mut emit = None;
	let mut hovered = false;
	if alpha > 0.55 {
		let resp = ui.interact(
			hit,
			Id::unique("spotify-island-volume"),
			Sense::click_and_drag(),
		);
		hovered = resp.hovered() || resp.dragged();
		if resp.hovered() || resp.dragged() {
			ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
		}
		if resp.drag_started() || resp.dragged() {
			if let Some(pos) = resp.interact_pointer_pos() {
				*volume = volume_from_fraction((pos.x - bar_left) / bar_w);
			}
		} else if resp.drag_stopped() || resp.clicked() {
			// One command per gesture: dragging must not flood the media worker.
			emit = Some(*volume);
		}
		let label = crate::i18n::translate_args(
			"spotify-island-volume-percent",
			&[("percent", volume.to_string().as_str())],
		);
		resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, label.clone()));
		resp.on_hover_text(&label);
	}
	let hover_k = motion::state(
		ui,
		motion::Fx::Hover,
		Id::unique("spotify-island-volume-hover"),
		hovered,
		0.18,
	);
	let fill = f32::from(*volume) / 100.0;
	let track = Rect::from_min_max(
		pos2(bar_left, center_y - 1.5),
		pos2(bar_right, center_y + 1.5),
	);
	clipped.rect_filled(track, 1.5, palette.border.gamma_multiply(alpha));
	let fill_right = bar_left + (bar_right - bar_left) * fill;
	if fill_right > bar_left {
		clipped.rect_filled(
			Rect::from_min_max(track.min, pos2(fill_right, track.max.y)),
			1.5,
			accent.gamma_multiply(alpha),
		);
	}
	if hover_k > 0.03 {
		clipped.circle_filled(
			pos2(fill_right.clamp(bar_left, bar_right), center_y),
			3.5,
			palette.text_strong.gamma_multiply(alpha),
		);
	}
	emit
}

fn paint_skip_icon(
	painter: &egui::Painter,
	center: Pos2,
	size: f32,
	forward: bool,
	color: Color32,
) {
	let half = size * 0.5;
	let dir = if forward { 1.0 } else { -1.0 };
	// Triangle pointing in `dir`.
	let tip = pos2(center.x + dir * (half * 0.52), center.y);
	let back_x = center.x - dir * (half * 0.85);
	let tri = vec![
		pos2(back_x, center.y - half * 0.82),
		pos2(back_x, center.y + half * 0.82),
		tip,
	];
	painter.add(Shape::convex_polygon(tri, color, Stroke::NONE));
	// Vertical stop bar at the tip side.
	let bar_x = center.x + dir * (half * 0.72);
	painter.rect_filled(
		Rect::from_center_size(pos2(bar_x, center.y), vec2(2.0, size * 0.84)),
		1.0,
		color,
	);
}

fn paint_play_pause_glyph(
	painter: &egui::Painter,
	center: Pos2,
	size: f32,
	pause_t: f32,
	color: Color32,
) {
	let half = size * 0.5;
	if pause_t > 0.02 {
		let bar_w = 2.6;
		let bar_h = size * 0.88 * (0.75 + 0.25 * pause_t);
		let sep = 2.4 * (0.6 + 0.4 * pause_t);
		let c = color.gamma_multiply(pause_t);
		painter.rect_filled(
			Rect::from_center_size(pos2(center.x - sep, center.y), vec2(bar_w, bar_h)),
			1.2,
			c,
		);
		painter.rect_filled(
			Rect::from_center_size(pos2(center.x + sep, center.y), vec2(bar_w, bar_h)),
			1.2,
			c,
		);
	}
	let play_t = 1.0 - pause_t;
	if play_t > 0.02 {
		let c = color.gamma_multiply(play_t);
		let s = 0.75 + 0.25 * play_t;
		let ox = 0.8;
		let tri = vec![
			pos2(center.x - half * 0.65 * s + ox, center.y - half * 0.88 * s),
			pos2(center.x - half * 0.65 * s + ox, center.y + half * 0.88 * s),
			pos2(center.x + half * 0.85 * s + ox, center.y),
		];
		painter.add(Shape::convex_polygon(tri, c, Stroke::NONE));
	}
}

fn layout_ellipsized(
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
	let ellipsis = "…";
	let chars: Vec<char> = text.chars().collect();
	let mut lo = 0usize;
	let mut hi = chars.len();
	while lo < hi {
		let mid = (lo + hi).div_ceil(2);
		let mut candidate: String = chars[..mid].iter().collect();
		candidate.push_str(ellipsis);
		let g = painter.layout_no_wrap(candidate, font.clone(), color);
		if g.size().x <= max_width {
			lo = mid;
		} else {
			hi = mid - 1;
		}
	}
	let mut out: String = chars[..lo].iter().collect();
	out.push_str(ellipsis);
	painter.layout_no_wrap(out, font, color)
}

/// Picks the most vivid, legible accent color from decoded album artwork
/// (ported from MelonMod's `Artwork.colors`).
pub fn extract_accent_color(image: &ColorImage) -> Color32 {
	let [w, h] = image.resolution();
	let pixels = image.pixels();
	if w == 0 || h == 0 || pixels.is_empty() {
		return SPOTIFY_GREEN;
	}
	let step = (w.min(h) / 24).max(1);
	let mut best_score = -1.0_f32;
	let mut best = SPOTIFY_GREEN;
	let mut y = 0;
	while y < h {
		let mut x = 0;
		while x < w {
			let px = pixels[y * w + x];
			if px.a() > 200 {
				let [r, g, b, _] = px.to_srgba_unmultiplied();
				let mx = r.max(g).max(b);
				let mn = r.min(g).min(b);
				let sat = if mx == 0 {
					0.0
				} else {
					f32::from(mx - mn) / f32::from(mx)
				};
				let score = sat * (0.35 + f32::from(mx) / 255.0) * if mx < 45 { 0.2 } else { 1.0 };
				if score > best_score {
					best_score = score;
					best = Color32::from_rgb(r, g, b);
				}
			}
			x += step;
		}
		y += step;
	}
	if best_score < 0.08 {
		return SPOTIFY_GREEN;
	}
	// Lift very dark vivid colors so equalizer bars and active fill remain luminous.
	let [r, g, b, _] = best.to_srgba_unmultiplied();
	let mx = r.max(g).max(b);
	if mx < 165 && mx > 0 {
		let gain = 185.0 / f32::from(mx);
		Color32::from_rgb(
			(f32::from(r) * gain).min(255.0) as u8,
			(f32::from(g) * gain).min(255.0) as u8,
			(f32::from(b) * gain).min(255.0) as u8,
		)
	} else {
		best
	}
}

/// Generates a rich procedural 96x96 album cover texture for demo mode tracks.
pub(crate) fn generate_demo_artwork(index: usize) -> Arc<ColorImage> {
	let spec = &DEMO_TRACKS[index % DEMO_TRACKS.len()];
	let size = 96usize;
	let mut pixels = vec![Color32::BLACK; size * size];
	let [c0, c1, c2] = spec.colors;
	let s = (size - 1) as f32;
	for y in 0..size {
		let fy = y as f32 / s;
		for x in 0..size {
			let fx = x as f32 / s;
			// Diagonal mesh gradient base.
			let diag = ((fx * 0.72 + fy * 0.65) - 0.12).clamp(0.0, 1.0);
			let base = design::mix(c1, c0, diag);
			// Glowing synth orb off-center.
			let dx = fx - 0.68;
			let dy = fy - 0.34;
			let dist = (dx * dx + dy * dy).sqrt();
			let orb = (1.0 - (dist / 0.44)).clamp(0.0, 1.0).powf(1.8);
			let mut col = design::mix(base, c2, orb * 0.78);
			// Subtle vinyl groove rings centered at (0.34, 0.68).
			let rx = fx - 0.36;
			let ry = fy - 0.66;
			let r = (rx * rx + ry * ry).sqrt();
			let ring = ((r * 34.0).sin() * 0.5 + 0.5) * (1.0 - (r / 0.55).clamp(0.0, 1.0));
			col = design::mix(col, Color32::WHITE, ring * 0.14);
			// Soft vignette at corners.
			let vx = fx - 0.5;
			let vy = fy - 0.5;
			let vig = ((vx * vx + vy * vy) * 1.15).clamp(0.0, 0.45);
			col = design::mix(col, Color32::from_rgb(8, 10, 16), vig);
			pixels[y * size + x] = col;
		}
	}
	Arc::new(ColorImage::new([size, size], pixels))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn duration_formatting_handles_zero_minutes_and_hours() {
		assert_eq!(format_duration_ms(0), "0:00");
		assert_eq!(format_duration_ms(9_500), "0:09");
		assert_eq!(format_duration_ms(84_000), "1:24");
		assert_eq!(format_duration_ms(225_000), "3:45");
		assert_eq!(format_duration_ms(3_661_000), "1:01:01");
	}

	#[test]
	fn progress_clamping_bounds_and_sanitizes_values() {
		assert_eq!(clamp_progress(-0.5), 0.0);
		assert_eq!(clamp_progress(0.42), 0.42);
		assert_eq!(clamp_progress(1.8), 1.0);
		assert_eq!(clamp_progress(f32::NAN), 0.0);
		assert_eq!(clamp_progress(f32::INFINITY), 0.0);

		let now = Instant::now();
		let track = SpotifyTrack {
			title: "Test".into(),
			artist: "Artist".into(),
			duration_ms: 100_000,
			position_ms: 95_000,
			playing: true,
			updated_at: Some(now - Duration::from_secs(20)),
			..SpotifyTrack::default()
		};
		assert_eq!(track.interpolated_position_ms(now), 100_000);
		assert_eq!(track.progress(now), 1.0);

		let paused = SpotifyTrack {
			playing: false,
			..track
		};
		assert_eq!(paused.interpolated_position_ms(now), 95_000);
		assert!((paused.progress(now) - 0.95).abs() < 1e-4);
	}

	#[test]
	fn seek_fractions_map_to_clamped_milliseconds() {
		assert_eq!(seek_fraction_to_ms(0.0, 200_000), 0);
		assert_eq!(seek_fraction_to_ms(0.5, 200_000), 100_000);
		assert_eq!(seek_fraction_to_ms(0.333, 1_000), 333);
		assert_eq!(seek_fraction_to_ms(-0.5, 200_000), 0);
		assert_eq!(seek_fraction_to_ms(1.5, 200_000), 200_000);
		assert_eq!(seek_fraction_to_ms(f32::NAN, 200_000), 0);
		assert_eq!(seek_fraction_to_ms(0.5, 0), 0);
		assert_eq!(seek_target(2.0, 200_000), 200_000);
	}

	#[test]
	fn volume_fractions_clamp_to_whole_percentages() {
		assert_eq!(volume_from_fraction(0.0), 0);
		assert_eq!(volume_from_fraction(0.555), 56);
		assert_eq!(volume_from_fraction(1.0), 100);
		assert_eq!(volume_from_fraction(-3.0), 0);
		assert_eq!(volume_from_fraction(9.0), 100);
		assert_eq!(volume_from_fraction(f32::NAN), 0);
	}

	#[test]
	fn repeat_button_cycles_and_option_commands_clamp() {
		assert_eq!(
			[
				RepeatMode::Off.next(),
				RepeatMode::All.next(),
				RepeatMode::One.next(),
			],
			[RepeatMode::All, RepeatMode::One, RepeatMode::Off]
		);
		let mut state = SpotifyState {
			demo_mode: true,
			..SpotifyState::default()
		};
		let now = Instant::now();
		state.emit_command(SpotifyCommand::SetVolume(150), now);
		state.emit_command(SpotifyCommand::SetShuffle(true), now);
		state.emit_command(SpotifyCommand::SetRepeat(RepeatMode::One), now);
		assert_eq!(
			(state.volume, state.shuffle, state.repeat),
			(100, true, RepeatMode::One)
		);
	}

	#[test]
	fn demo_mode_cycles_tracks_toggles_playback_and_seeks() {
		let mut state = SpotifyState {
			demo_mode: true,
			..SpotifyState::default()
		};
		let t0 = Instant::now();
		let first = state.current_demo_track(t0);
		assert_eq!(first.title, DEMO_TRACKS[0].title);
		assert!(first.playing);
		assert!(first.artwork.is_some());

		// Toggle pause.
		state.apply_demo_command(SpotifyCommand::TogglePlayPause, t0);
		let paused = state.current_demo_track(t0 + Duration::from_secs(5));
		assert!(!paused.playing);
		assert_eq!(paused.position_ms, first.position_ms);

		// Next cycles through all 3 demo tracks and wraps around.
		state.apply_demo_command(SpotifyCommand::Next, t0);
		assert_eq!(state.current_demo_track(t0).title, DEMO_TRACKS[1].title);
		state.apply_demo_command(SpotifyCommand::Next, t0);
		assert_eq!(state.current_demo_track(t0).title, DEMO_TRACKS[2].title);
		state.apply_demo_command(SpotifyCommand::Next, t0);
		assert_eq!(state.current_demo_track(t0).title, DEMO_TRACKS[0].title);

		// Seek clamps to track duration.
		state.apply_demo_command(SpotifyCommand::Seek(120_000), t0);
		assert_eq!(state.current_demo_track(t0).position_ms, 120_000);
		state.apply_demo_command(SpotifyCommand::Seek(999_999), t0);
		assert_eq!(
			state.current_demo_track(t0).position_ms,
			DEMO_TRACKS[0].duration_ms
		);

		// Previous when > 3.5s restarts track; Previous at 0 goes to previous track.
		state.apply_demo_command(SpotifyCommand::Previous, t0);
		assert_eq!(state.current_demo_track(t0).title, DEMO_TRACKS[0].title);
		assert_eq!(state.current_demo_track(t0).position_ms, 0);
		state.apply_demo_command(SpotifyCommand::Previous, t0);
		assert_eq!(state.current_demo_track(t0).title, DEMO_TRACKS[2].title);
	}

	#[test]
	fn morph_targets_respect_bounds_and_capsule_radius() {
		let (compact_wide, expanded_wide) = morph_widths(1280.0, 140.0);
		assert!((COMPACT_MIN_WIDTH..=COMPACT_MAX_WIDTH).contains(&compact_wide));
		assert_eq!(expanded_wide, EXPANDED_WIDTH);
		assert!(expanded_wide > compact_wide);

		// Narrow window clamps safely below window control overlap.
		let (compact_narrow, expanded_narrow) = morph_widths(600.0, 220.0);
		assert!(compact_narrow <= 600.0 - 316.0);
		assert!(expanded_narrow <= 600.0 - 296.0);

		assert_eq!(
			morph_corner_radius(COMPACT_HEIGHT, 0.0),
			COMPACT_HEIGHT * 0.5
		);
		assert_eq!(morph_corner_radius(EXPANDED_HEIGHT, 1.0), 22.0);
	}

	#[test]
	fn accent_extraction_prefers_vivid_pixels_and_demo_artwork_has_color() {
		let cover = generate_demo_artwork(0);
		assert_eq!(cover.resolution(), [96, 96]);
		let accent = extract_accent_color(&cover);
		let [r, g, b, _] = accent.to_srgba_unmultiplied();
		assert!(
			r.max(g).max(b) >= 165,
			"accent should stay luminous: {accent:?}"
		);

		let blank = ColorImage::new([4, 4], vec![Color32::from_rgb(20, 20, 20); 16]);
		assert_eq!(extract_accent_color(&blank), SPOTIFY_GREEN);
	}
}
