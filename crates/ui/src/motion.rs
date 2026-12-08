//! Paint-only motion. Layout, keyboard focus and hit areas stay at their final positions.
//!
//! All animations are gated through [`Fx`] and [`on`], which respect the built-in Animations
//! plugin, its per-category switches, its playback [`speed`] multiplier, OS Reduce Motion
//! (`style.animation_time == 0.0`), and `MELON_REDUCE_MOTION=1`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use egui::{Context, Id, LayerId, Order, Rect, Response, Ui, emath::TSTransform};

/// Animation categories controlled by the built-in Animations plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fx {
	/// Popups, context menus, tooltips, dialogs, toasts, media zoom and height reveals.
	Popups,
	/// Sliding selection highlights, rail pills, segmented tabs and keyboard focus glide.
	Highlights,
	/// Message arrivals, composer bars, typing indicator, search cascades and jump pills.
	Messages,
	/// Reaction fly arcs, chip pops, count rolls, radial bursts and emoji/sticker picker cells.
	Reactions,
	/// Hover wakes, press feedback, iOS switches, sliders and icon/control micro-motion.
	Hover,
	/// Conversation switches, settings pages, server switches, launch-in and theme crossfade.
	Pages,
	/// Voice calls, ringing, connecting, participant tiles, call bar and screen shares.
	Calls,
}

/// Per-category switches and playback speed for the built-in Animations plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
	pub popups: bool,
	pub highlights: bool,
	pub messages: bool,
	pub reactions: bool,
	pub hover: bool,
	pub pages: bool,
	pub calls: bool,
	/// Playback speed as a percentage of normal (`50` = 0.5x, `100` = 1.0x, `200` = 2.0x).
	pub speed_percent: u16,
}

impl Default for Settings {
	fn default() -> Self {
		Self {
			popups: true,
			highlights: true,
			messages: true,
			reactions: true,
			hover: true,
			pages: true,
			calls: true,
			speed_percent: 100,
		}
	}
}

impl Settings {
	pub const MIN_SPEED_PERCENT: u16 = 50;
	pub const MAX_SPEED_PERCENT: u16 = 200;

	pub fn enabled(self, fx: Fx) -> bool {
		match fx {
			Fx::Popups => self.popups,
			Fx::Highlights => self.highlights,
			Fx::Messages => self.messages,
			Fx::Reactions => self.reactions,
			Fx::Hover => self.hover,
			Fx::Pages => self.pages,
			Fx::Calls => self.calls,
		}
	}

	/// Speed multiplier in `0.5..=2.0` (`1.0` normal, `2.0` twice as fast).
	pub fn speed(self) -> f32 {
		f32::from(
			self.speed_percent
				.clamp(Self::MIN_SPEED_PERCENT, Self::MAX_SPEED_PERCENT),
		) / 100.0
	}
}

#[derive(Clone, Copy)]
struct Published {
	enabled: bool,
	settings: Settings,
}

impl Default for Published {
	fn default() -> Self {
		Self {
			enabled: true,
			settings: Settings::default(),
		}
	}
}

const SETTINGS_KEY: &str = "motion-settings";

fn reduce_motion_env() -> bool {
	static REDUCED: OnceLock<bool> = OnceLock::new();
	*REDUCED.get_or_init(|| {
		std::env::var_os("MELON_REDUCE_MOTION").as_deref() == Some(std::ffi::OsStr::new("1"))
	})
}

fn published(ctx: &Context) -> Published {
	ctx.data(|data| data.get_temp::<Published>(Id::unique(SETTINGS_KEY)))
		.unwrap_or_default()
}

/// Publishes the Animations plugin switch and per-category settings for `ctx`.
pub fn publish(ctx: &Context, enabled: bool, settings: Settings) {
	ctx.data_mut(|data| {
		data.insert_temp(Id::unique(SETTINGS_KEY), Published { enabled, settings });
	});
}

/// Whether animations in category `fx` should run on `ctx`.
///
/// Returns `false` when the Animations plugin is off, category `fx` is off,
/// `MELON_REDUCE_MOTION=1`, or `style.animation_time <= 0.0`.
pub fn on(ctx: &Context, fx: Fx) -> bool {
	if ctx.global_style().animation_time <= 0.0 || reduce_motion_env() {
		return false;
	}
	let state = published(ctx);
	state.enabled && state.settings.enabled(fx)
}

/// Active playback speed multiplier for `ctx` in `0.5..=2.0` (`1.0` normal).
pub fn speed(ctx: &Context) -> f32 {
	published(ctx).settings.speed()
}

/// Effective duration in seconds for `fx`, scaled by [`speed`].
/// Returns `0.0` when `fx` is disabled so callers snap immediately.
pub fn duration(ctx: &Context, fx: Fx, base_seconds: f32) -> f32 {
	if !on(ctx, fx) || base_seconds <= 0.0 {
		0.0
	} else {
		base_seconds / speed(ctx)
	}
}

/// Effective duration derived from `style.animation_time * scale / speed`, or `0.0` when disabled.
pub fn scaled_time(ctx: &Context, fx: Fx, scale: f32) -> f32 {
	if !on(ctx, fx) || scale <= 0.0 {
		0.0
	} else {
		ctx.global_style().animation_time * scale / speed(ctx)
	}
}

/// Applying the curve to the live progress keeps both directions continuous when retargeted.
pub fn state(ui: &Ui, fx: Fx, id: Id, active: bool, pace: f32) -> f32 {
	let time = scaled_time(ui.ctx(), fx, pace);
	let t = ui.ctx().animate_bool_with_time(id, active, time);
	t * t * (3.0 - 2.0 * t)
}

/// Hover highlight: lights at once under the pointer and trails off once it leaves, so a
/// sweep across a list leaves a short, soft wake.
pub fn hover(ui: &Ui, fx: Fx, id: Id, on_state: bool, pace: f32) -> f32 {
	let time = if on_state {
		0.0
	} else {
		scaled_time(ui.ctx(), fx, pace)
	};
	let t = ui.ctx().animate_bool_with_time(id, on_state, time);
	t * t * (3.0 - 2.0 * t)
}

/// A pointer press gets paint feedback on the first frame, then releases with easing.
pub fn press(ui: &Ui, fx: Fx, response: &Response) -> f32 {
	if !on(ui.ctx(), fx) {
		return 0.0;
	}
	let down = ui.is_enabled() && response.is_pointer_button_down_on();
	let pressure = ui.ctx().animate_bool_with_time(
		response.id.with("pressure"),
		down,
		scaled_time(ui.ctx(), fx, if down { 0.35 } else { 0.8 }),
	);
	if down { pressure.max(0.45) } else { pressure }
}

/// Fade between destination IDs in a single view, without retaining state per destination.
/// Returns the eased progress so callers can add movement on top.
pub fn destination(
	ui: &mut Ui,
	fx: Fx,
	slot: Id,
	destination: Id,
	duration_scale: f32,
	floor: f32,
) -> f32 {
	let t = arrival(ui.ctx(), fx, slot, destination, duration_scale);
	if t < 1.0 {
		ui.multiply_opacity(egui::lerp(floor..=1.0, t));
	}
	t
}

/// Where a region's paint starts, for [`slide`].
pub fn paint_mark(ui: &Ui) -> egui::layers::ShapeIdx {
	ui.ctx().graphics(|graphics| {
		graphics
			.get(ui.layer_id())
			.map_or(egui::layers::ShapeIdx(0), |list| list.next_idx())
	})
}

/// Offsets everything painted since `mark`, after pixel snapping so it lands without a jump.
pub fn slide(ui: &Ui, mark: egui::layers::ShapeIdx, offset: egui::Vec2) {
	if offset.length_sq() > 0.0 {
		ui.ctx().graphics_mut(|graphics| {
			let list = graphics.entry(ui.layer_id());
			let end = list.next_idx();
			list.transform_after_rounding_range(mark, end, TSTransform::from_translation(offset));
		});
	}
}

/// Eased 0..1 progress since `key` last changed under `slot`; 1.0 once settled.
pub fn arrival(ctx: &Context, fx: Fx, slot: Id, key: Id, duration_scale: f32) -> f32 {
	let now = ctx.input(|input| input.time);
	let dur = f64::from(scaled_time(ctx, fx, duration_scale));
	let start = ctx.data_mut(|data| {
		let state = data.get_temp_mut_or(slot, (key, f64::NEG_INFINITY));
		if state.0 != key {
			*state = (key, now);
		}
		state.1
	});
	if dur <= 0.0 || now - start >= dur {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - start) / dur) as f32)
}

/// Eased 0..1 progress since `slot` was first seen; 1.0 once settled. Unlike [`arrival`],
/// the first sight is the start, for things that only exist once they arrive.
pub fn since_seen(ctx: &Context, fx: Fx, slot: Id, duration_scale: f32) -> f32 {
	let now = ctx.input(|input| input.time);
	let start = ctx.data_mut(|data| *data.get_temp_mut_or(slot, now));
	let dur = f64::from(scaled_time(ctx, fx, duration_scale));
	if dur <= 0.0 || now - start >= dur {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - start) / dur) as f32)
}

/// Eased 0..1 progress since `id` started being shown: call it every frame the thing is
/// visible; a frame without a call means it left, so the next showing animates again.
pub fn appear(ctx: &Context, fx: Fx, id: Id, duration_scale: f32) -> f32 {
	let now = ctx.input(|input| input.time);
	let frame = ctx.cumulative_frame_nr();
	let start = ctx.data_mut(|data| {
		let state = data.get_temp_mut_or(id, (now, frame));
		if state.1 + 1 < frame {
			state.0 = now;
		}
		state.1 = frame;
		state.0
	});
	let dur = f64::from(scaled_time(ctx, fx, duration_scale));
	if dur <= 0.0 || now - start >= dur {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - start) / dur) as f32)
}

/// Fast, confident deceleration (the `cubic-bezier(0.16, 1, 0.3, 1)` family).
pub fn expo_out(t: f32) -> f32 {
	if t >= 1.0 {
		1.0
	} else {
		1.0 - 2f32.powf(-10.0 * t.max(0.0))
	}
}

#[derive(Clone, Copy)]
struct Spring<const N: usize> {
	value: [f32; N],
	velocity: [f32; N],
	time: f64,
}

/// Damped springs, one per component. `response` is the period in seconds, as in Apple's
/// `spring(response:dampingFraction:)`. A value left untouched for a while snaps, so a
/// highlight scrolled out of view does not fly in from where it was last seen.
fn springs<const N: usize>(
	ctx: &Context,
	fx: Fx,
	id: Id,
	target: [f32; N],
	response: [f32; N],
	damping: f32,
) -> [f32; N] {
	let now = ctx.input(|input| input.time);
	let fresh = Spring {
		value: target,
		velocity: [0.0; N],
		time: now,
	};
	let mut state = ctx.data_mut(|data| *data.get_temp_mut_or(id, fresh));
	let elapsed = (now - state.time) as f32;
	if !on(ctx, fx) || elapsed > 0.25 {
		state = fresh;
	} else if elapsed > 0.0 {
		// Fixed sub-steps keep stiff springs stable at any frame rate; later passes of the
		// same frame see zero elapsed time and do not advance twice.
		let rate = speed(ctx);
		let steps = (elapsed * 240.0).ceil().max(1.0);
		let h = elapsed / steps;
		let mut moving = false;
		for i in 0..N {
			let omega = std::f32::consts::TAU / (response[i] / rate).max(0.05);
			let (k, c) = (omega * omega, 2.0 * damping * omega);
			let (mut x, mut v) = (state.value[i], state.velocity[i]);
			for _ in 0..steps as u32 {
				v += (k * (target[i] - x) - c * v) * h;
				x += v * h;
			}
			if (target[i] - x).abs() < 0.02 && v.abs() < 0.2 {
				(x, v) = (target[i], 0.0);
			} else {
				moving = true;
			}
			(state.value[i], state.velocity[i]) = (x, v);
		}
		state.time = now;
		if moving {
			ctx.request_repaint();
		}
	}
	ctx.data_mut(|data| data.insert_temp(id, state));
	state.value
}

/// A single damped spring for values that should feel physical and decisive.
pub fn spring(ctx: &Context, fx: Fx, id: Id, target: f32, response: f32) -> f32 {
	springs(ctx, fx, id, [target], [response], 0.84)[0]
}

/// Restarts spring `id` from `value` at rest, so its next read springs back to the target.
fn kick(ctx: &Context, fx: Fx, id: Id, value: f32) {
	if !on(ctx, fx) {
		return;
	}
	let now = ctx.input(|input| input.time);
	ctx.data_mut(|data| {
		data.insert_temp(
			id,
			Spring {
				value: [value],
				velocity: [0.0],
				time: now,
			},
		);
	});
	ctx.request_repaint();
}

/// Restarts spring `id` at `value` with initial `velocity`, e.g. for an impact `1.0 -> peak -> 1.0` pop.
fn kick_velocity(ctx: &Context, fx: Fx, id: Id, value: f32, velocity: f32) {
	if !on(ctx, fx) {
		return;
	}
	let now = ctx.input(|input| input.time);
	ctx.data_mut(|data| {
		data.insert_temp(
			id,
			Spring {
				value: [value],
				velocity: [velocity],
				time: now,
			},
		);
	});
	ctx.request_repaint();
}

/// Computes the initial outward velocity needed for an underdamped spring starting at `1.0`
/// to reach `peak` on its first crest before springing back to `1.0`.
pub fn pop_impulse_velocity(peak: f32, response: f32, damping: f32, rate: f32) -> f32 {
	let delta = peak - 1.0;
	if delta.abs() <= f32::EPSILON {
		return 0.0;
	}
	let omega = std::f32::consts::TAU / (response / rate.max(0.1)).max(0.05);
	let zeta = damping.clamp(0.05, 0.95);
	let sqrt_term = (1.0 - zeta * zeta).sqrt();
	let crest_factor = (-zeta * zeta.acos() / sqrt_term).exp();
	delta * omega / crest_factor.max(1e-3)
}

/// Remembers `key` under `id` and reports whether it changed: `None` on first sight,
/// `Some(true)` when it differs from last frame's.
fn changed(ctx: &Context, id: Id, key: u64) -> Option<bool> {
	ctx.data_mut(|data| {
		let previous = data.get_temp::<u64>(id);
		data.insert_temp(id, key);
		previous.map(|previous| previous != key)
	})
}

/// Scale for something that springs into place. A change of `key` (what it shows) kicks the
/// scale to `bump`; first sight starts at `first` when given, otherwise appears at rest.
pub fn pop(ctx: &Context, fx: Fx, id: Id, key: u64, first: Option<f32>, bump: f32) -> f32 {
	let spring_id = id.with("pop");
	match changed(ctx, id.with("pop-key"), key) {
		None => {
			if let Some(first) = first {
				kick(ctx, fx, spring_id, first);
			}
		}
		Some(true) => kick(ctx, fx, spring_id, bump),
		Some(false) => {}
	}
	springs(ctx, fx, spring_id, [1.0], [0.24], 0.76)[0]
}

/// Impulse-driven spring pop: whenever `key` changes, springs smoothly `1.0 -> peak -> 1.0`.
pub fn pop_peak(ctx: &Context, fx: Fx, id: Id, key: u64, peak: f32) -> f32 {
	const RESPONSE: f32 = 0.30;
	const DAMPING: f32 = 0.50;
	let spring_id = id.with("pop-peak");
	if changed(ctx, id.with("pop-peak-key"), key) == Some(true) {
		let v0 = pop_impulse_velocity(peak, RESPONSE, DAMPING, speed(ctx));
		kick_velocity(ctx, fx, spring_id, 1.0, v0);
	}
	springs(ctx, fx, spring_id, [1.0], [RESPONSE], DAMPING)[0]
}

/// Scales everything painted since `mark` about `center`, after pixel snapping.
pub fn scale_since(ui: &Ui, mark: egui::layers::ShapeIdx, center: egui::Pos2, scale: f32) {
	if (scale - 1.0).abs() > 1e-3 {
		ui.ctx().graphics_mut(|graphics| {
			let list = graphics.entry(ui.layer_id());
			let end = list.next_idx();
			list.transform_after_rounding_range(
				mark,
				end,
				TSTransform::new(center.to_vec2() * (1.0 - scale), scale),
			);
		});
	}
}

/// While a number changes: the value shown before and the eased progress of the roll.
pub fn roll(ctx: &Context, fx: Fx, id: Id, value: u64) -> Option<(u64, f32)> {
	roll_held(ctx, fx, id, value, false).1
}

/// Like [`roll`], but when `hold` is true (e.g. while a flying sprite is still in transit
/// toward this chip), holds the previously committed value so the digit rolls right on impact.
/// Returns `(displayed_value, Option<(from_value, eased_t)>)`.
pub fn roll_held(
	ctx: &Context,
	fx: Fx,
	id: Id,
	value: u64,
	hold: bool,
) -> (u64, Option<(u64, f32)>) {
	let key = id.with("roll");
	if !on(ctx, fx) {
		ctx.data_mut(|data| data.insert_temp(key, (value, value, f64::NEG_INFINITY)));
		return (value, None);
	}
	let now = ctx.input(|input| input.time);
	let (shown, previous, start) = ctx.data_mut(|data| {
		let existing = data.get_temp::<(u64, u64, f64)>(key);
		if hold {
			let state = existing.unwrap_or((0, 0, f64::NEG_INFINITY));
			data.insert_temp(key, state);
			return state;
		}
		let (shown, previous, start) = existing.unwrap_or((value, value, f64::NEG_INFINITY));
		let state = if shown == value {
			(shown, previous, start)
		} else {
			(value, shown, now)
		};
		data.insert_temp(key, state);
		state
	});
	if hold {
		return (shown, None);
	}
	let dur = f64::from(scaled_time(ctx, fx, 2.4));
	if dur <= 0.0 || now - start >= dur {
		return (value, None);
	}
	ctx.request_repaint();
	(
		value,
		Some((previous, expo_out(((now - start) / dur) as f32))),
	)
}

/// Paints a rolling number in `rect`: the old text leaves upward as the new one rises in
/// (downward when the value fell), clipped to the slot so neither spills out.
pub fn paint_roll(
	painter: &egui::Painter,
	rect: Rect,
	(from, to): (u64, u64),
	t: f32,
	font: egui::FontId,
	color: egui::Color32,
) {
	let painter = painter.with_clip_rect(
		painter
			.clip_rect()
			.intersect(rect.expand2(egui::vec2(2.0, 0.0))),
	);
	let travel = rect.height() * 0.85 * if to >= from { 1.0 } else { -1.0 };
	for (text, offset, alpha) in [(from, -travel * t, 1.0 - t), (to, travel * (1.0 - t), t)] {
		let galley = painter.layout_no_wrap(text.to_string(), font.clone(), color);
		let pos = egui::pos2(
			rect.right() - galley.size().x,
			rect.center().y - galley.size().y / 2.0 + offset,
		);
		painter.galley(pos, galley, color.gamma_multiply(alpha));
	}
}

/// A ring of dots that bursts outward from `center` once each time `key` changes.
pub fn burst(
	ui: &Ui,
	fx: Fx,
	id: Id,
	key: u64,
	center: egui::Pos2,
	radius: f32,
	color: egui::Color32,
) {
	let ctx = ui.ctx();
	let now = ctx.input(|input| input.time);
	let start_id = id.with("burst-start");
	// Plays when the key changes to a non-zero value: turning on, not off.
	if changed(ctx, id.with("burst-key"), key) == Some(true) && key != 0 && on(ctx, fx) {
		ctx.data_mut(|data| data.insert_temp(start_id, now));
	}
	let Some(start) = ctx.data(|data| data.get_temp::<f64>(start_id)) else {
		return;
	};
	let dur = f64::from(scaled_time(ctx, fx, 3.6));
	if dur <= 0.0 || now - start >= dur {
		return;
	}
	ctx.request_repaint();
	let t = ((now - start) / dur) as f32;
	let out = expo_out(t);
	for i in 0..8 {
		let angle = i as f32 * std::f32::consts::TAU / 8.0 + 0.3;
		let direction = egui::vec2(angle.cos(), angle.sin());
		let size = if i % 2 == 0 { 2.6 } else { 1.8 } * (1.0 - t);
		ui.painter().circle_filled(
			center + direction * (radius + 14.0 * out),
			size,
			color.gamma_multiply(1.0 - t * t),
		);
	}
}

/// Horizontal offset of a short, damped "no" shake. Call it every frame the thing is shown;
/// it plays when it appears and again each time `key` changes.
pub fn shake(ctx: &Context, fx: Fx, id: Id, key: u64) -> f32 {
	let now = ctx.input(|input| input.time);
	let frame = ctx.cumulative_frame_nr();
	let start = ctx.data_mut(|data| {
		let state = data.get_temp_mut_or(id, (now, frame, key));
		if state.1 + 1 < frame || state.2 != key {
			state.0 = now;
		}
		state.1 = frame;
		state.2 = key;
		state.0
	});
	let dur = f64::from(duration(ctx, fx, 0.42));
	if dur <= 0.0 || now - start >= dur {
		return 0.0;
	}
	ctx.request_repaint();
	let t = ((now - start) / dur) as f32;
	8.0 * (1.0 - t).powi(2) * (t * std::f32::consts::TAU * 3.5).sin()
}

/// Entrance progress of list item `index` after the list appeared under `key`: each item starts
/// 25 ms after the one before, capped so a long list never waits.
pub fn stagger(ctx: &Context, fx: Fx, slot: Id, key: Id, index: usize) -> f32 {
	let now = ctx.input(|input| input.time);
	let start = ctx.data_mut(|data| {
		let state = data.get_temp_mut_or(slot, (key, now));
		if state.0 != key {
			*state = (key, now);
		}
		state.1
	});
	let dur = f64::from(scaled_time(ctx, fx, 2.0));
	let step = f64::from(duration(ctx, fx, 0.025));
	let begin = start + step * index.min(8) as f64;
	if dur <= 0.0 || now - begin >= dur {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - begin) / dur).max(0.0) as f32)
}

/// Entrance of main-window region `index` (rail, chat, members) the first time it shows in
/// this run: each region follows the one before it in.
pub fn launch(ctx: &Context, index: usize) -> f32 {
	// Unit tests find widgets by where they are painted.
	if cfg!(test) {
		return 1.0;
	}
	let now = ctx.input(|input| input.time);
	let start = ctx.data_mut(|data| *data.get_temp_mut_or(Id::unique("launch-start"), now));
	let dur = f64::from(scaled_time(ctx, Fx::Pages, 1.6));
	let step = f64::from(duration(ctx, Fx::Pages, 0.035));
	let begin = start + step * index as f64;
	if dur <= 0.0 || now - begin >= dur {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - begin) / dur).max(0.0) as f32)
}

/// Fades and lifts what `add` paints by its region's launch progress.
pub fn launch_in<R>(ui: &mut Ui, index: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
	let t = launch(ui.ctx(), index);
	if t >= 1.0 {
		return add(ui);
	}
	let (mark, opacity) = (paint_mark(ui), ui.opacity());
	ui.multiply_opacity(egui::lerp(0.05..=1.0, t));
	let result = add(ui);
	ui.set_opacity(opacity);
	slide(ui, mark, egui::vec2(0.0, 8.0 * (1.0 - t)));
	result
}

/// Opens and closes `add` by animating its height. Opening lays the content out in full,
/// clipped to the visible part; the parent advances only that far, so hidden rows take no
/// clicks. Closing replays the last open frame, fading inside the shrinking clip, since the
/// content is often gone by then (a call that ended). Returns `None` while closed or closing.
pub fn reveal<R>(
	ui: &mut Ui,
	fx: Fx,
	id: Id,
	open: bool,
	add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
	let t = state(
		ui,
		fx,
		id.with("reveal"),
		open,
		if open { 1.4 } else { 1.0 },
	);
	let height_id = id.with("reveal-height");
	let kept_id = id.with("reveal-kept");
	if t <= 0.0 {
		ui.ctx().data_mut(|data| data.remove::<Kept>(kept_id));
		return None;
	}
	let top = ui.cursor().min;
	let clip = ui.clip_rect();
	let window = |shown: f32| {
		clip.intersect(Rect::from_min_max(
			egui::pos2(clip.left(), top.y),
			egui::pos2(clip.right(), top.y + shown),
		))
	};
	if !open {
		let height = ui
			.ctx()
			.data(|data| data.get_temp::<f32>(height_id))
			.unwrap_or(0.0);
		if let Some(kept) = ui.ctx().data(|data| data.get_temp::<Kept>(kept_id)) {
			let visible = window(height * t);
			let shift = TSTransform::from_translation(egui::vec2(0.0, top.y - kept.top));
			ui.ctx().graphics_mut(|graphics| {
				let list = graphics.entry(ui.layer_id());
				for clipped in kept.shapes.iter() {
					let mut clipped = clipped.clone();
					clipped.shape.transform(shift);
					fade_shape(&mut clipped.shape, t);
					clipped.clip_rect = shift.mul_rect(clipped.clip_rect).intersect(visible);
					let idx = list.add(clipped.clip_rect, egui::Shape::Noop);
					list.mutate_shape(idx, |slot| *slot = clipped);
				}
			});
		}
		ui.allocate_exact_size(egui::vec2(0.0, height * t), egui::Sense::hover());
		return None;
	}
	let mark = paint_mark(ui);
	let (inner, measured) = if t >= 1.0 {
		let inner = ui.scope(add);
		let height = inner.response.rect.height();
		(inner.inner, height)
	} else {
		let height = ui
			.ctx()
			.data(|data| data.get_temp::<f32>(height_id))
			.unwrap_or(0.0);
		let mut child = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(Rect::from_min_size(
					top,
					egui::vec2(ui.available_width(), f32::INFINITY),
				))
				.layout(*ui.layout()),
		);
		child.set_clip_rect(window(height * t));
		child.multiply_opacity(t);
		let inner = add(&mut child);
		let measured = child.min_rect().height();
		ui.allocate_exact_size(egui::vec2(0.0, measured * t), egui::Sense::hover());
		(inner, measured)
	};
	ui.ctx()
		.data_mut(|data| data.insert_temp(height_id, measured));
	// ponytail: clones the region's paint each open frame so a close can replay it; regions
	// over the cap close without the replay. With motion off a close snaps, so nothing is kept.
	if on(ui.ctx(), fx) {
		let shapes = ui.ctx().graphics(|graphics| {
			graphics.get(ui.layer_id()).map(|list| {
				list.all_entries()
					.skip(mark.0)
					.take(MAX_KEPT_SHAPES + 1)
					.cloned()
					.collect::<Vec<_>>()
			})
		});
		if let Some(shapes) = shapes.filter(|shapes| shapes.len() <= MAX_KEPT_SHAPES) {
			ui.ctx().data_mut(|data| {
				data.insert_temp(
					kept_id,
					Kept {
						shapes: std::sync::Arc::new(shapes),
						top: top.y,
					},
				);
			});
		}
	} else {
		ui.ctx().data_mut(|data| data.remove::<Kept>(kept_id));
	}
	Some(inner)
}

const MAX_KEPT_SHAPES: usize = 1_500;

#[derive(Clone)]
struct Kept {
	shapes: std::sync::Arc<Vec<egui::epaint::ClippedShape>>,
	top: f32,
}

/// Captures shapes painted on `ui`'s layer since `mark`, capped to keep memory bounded.
pub fn capture_shapes(
	ui: &Ui,
	mark: egui::layers::ShapeIdx,
) -> Option<std::sync::Arc<Vec<egui::epaint::ClippedShape>>> {
	let shapes = ui.ctx().graphics(|graphics| {
		graphics.get(ui.layer_id()).map(|list| {
			list.all_entries()
				.skip(mark.0)
				.take(MAX_KEPT_SHAPES + 1)
				.cloned()
				.collect::<Vec<_>>()
		})
	})?;
	(shapes.len() <= MAX_KEPT_SHAPES).then(|| std::sync::Arc::new(shapes))
}

/// Replays captured shapes on `ui`'s layer, transformed, faded and intersected with `clip`.
pub fn paint_ghost_shapes(
	ui: &Ui,
	shapes: &[egui::epaint::ClippedShape],
	clip: Rect,
	transform: TSTransform,
	opacity: f32,
) {
	let opacity = opacity.clamp(0.0, 1.0);
	if opacity <= 0.01 || shapes.is_empty() {
		return;
	}
	ui.ctx().graphics_mut(|graphics| {
		let list = graphics.entry(ui.layer_id());
		for clipped in shapes {
			let mut clipped = clipped.clone();
			fade_shape(&mut clipped.shape, opacity);
			clipped.clip_rect = transform.mul_rect(clipped.clip_rect).intersect(clip);
			clipped.transform_after_tessellation = transform * clipped.transform_after_tessellation;
			let idx = list.add(clipped.clip_rect, egui::Shape::Noop);
			list.mutate_shape(idx, |slot| *slot = clipped);
		}
	});
}

#[derive(Clone, Copy)]
struct ZoomSubject {
	target: Rect,
	start: usize,
	end: usize,
}

#[derive(Clone, Copy)]
struct ZoomSnapshot {
	origin: Rect,
	target: Rect,
	start: usize,
	end: usize,
}

/// Tags `layer` with the [`Fx`] category that controls its layer entrance and exit ghost.
pub fn set_layer_fx(ctx: &Context, layer: LayerId, fx: Fx) {
	ctx.data_mut(|data| data.insert_temp(Id::unique("layer-fx").with(layer), fx));
}

/// Marks `layer` as handling its own entrance (e.g. via [`crate::ui_fx::pop_in`]), so
/// [`Layers`] skips double-scaling on enter while still painting its exit ghost.
pub fn suppress_layer_entrance(ctx: &Context, layer: LayerId) {
	ctx.data_mut(|data| data.insert_temp(Id::unique("layer-custom-enter").with(layer), true));
}

/// Remembers the rect a click opened something from (a thumbnail), so the layer it opens can
/// grow out of it and shrink back into it.
pub fn zoom_from(ctx: &Context, rect: Rect) {
	zoom_from_fx(ctx, Fx::Popups, rect);
}

/// Like [`zoom_from`], gated on category `fx` (e.g. [`Fx::Calls`] for fullscreen streams).
pub fn zoom_from_fx(ctx: &Context, fx: Fx, rect: Rect) {
	if !on(ctx, fx) || !rect.is_finite() || !rect.is_positive() {
		return;
	}
	let now = ctx.input(|input| input.time);
	ctx.data_mut(|data| data.insert_temp(Id::unique("zoom-origin"), (rect, now, fx)));
}

/// Where an open layer shows its subject this frame; paired with [`zoom_from`].
pub fn zoom_to(ctx: &Context, layer: LayerId, rect: Rect) {
	zoom_subject_fx(
		ctx,
		Fx::Popups,
		layer,
		rect,
		egui::layers::ShapeIdx(0),
		egui::layers::ShapeIdx(usize::MAX),
	);
}

/// Like [`zoom_to`], restricting the zoom transform to shapes painted in `start..end` so
/// surrounding chrome (top bar, close button, filmstrip) fades cleanly in place instead of
/// flying out of the thumbnail.
pub fn zoom_subject(
	ctx: &Context,
	layer: LayerId,
	rect: Rect,
	start: egui::layers::ShapeIdx,
	end: egui::layers::ShapeIdx,
) {
	zoom_subject_fx(ctx, Fx::Popups, layer, rect, start, end);
}

/// Like [`zoom_subject`], gated on category `fx` (e.g. [`Fx::Calls`] for fullscreen streams).
pub fn zoom_subject_fx(
	ctx: &Context,
	fx: Fx,
	layer: LayerId,
	rect: Rect,
	start: egui::layers::ShapeIdx,
	end: egui::layers::ShapeIdx,
) {
	set_layer_fx(ctx, layer, fx);
	if !on(ctx, fx) || !rect.is_finite() || !rect.is_positive() {
		return;
	}
	ctx.data_mut(|data| {
		data.insert_temp(
			Id::unique("zoom-target").with(layer),
			ZoomSubject {
				target: rect,
				start: start.0,
				end: end.0,
			},
		);
	});
}

/// Paints a checkmark drawn on to `progress` (0..=1) of its stroke.
pub fn paint_check(painter: &egui::Painter, rect: Rect, progress: f32, stroke: egui::Stroke) {
	let point = |x: f32, y: f32| rect.min + egui::vec2(x * rect.width(), y * rect.height());
	let (a, b, c) = (point(0.2, 0.52), point(0.42, 0.74), point(0.8, 0.28));
	let (first, second) = ((b - a).length(), (c - b).length());
	let drawn = progress.clamp(0.0, 1.0) * (first + second);
	if drawn <= 0.0 {
		return;
	}
	let mut points = vec![a];
	if drawn <= first {
		points.push(a + (b - a) * (drawn / first));
	} else {
		points.push(b);
		points.push(b + (c - b) * ((drawn - first) / second));
	}
	painter.add(egui::Shape::line(points, stroke));
}

/// Shared-element highlight that travels between rows, like Motion's `layoutId`. The edge
/// leading the move runs ahead of the trailing one, so the shape stretches in flight and
/// settles back onto its row.
pub fn glide(ctx: &Context, fx: Fx, id: Id, target: Rect) -> Rect {
	let previous = ctx.data(|data| data.get_temp::<Spring<4>>(id).map(|s| s.value));
	let (lead, trail) = (0.24, 0.34);
	let response = match previous {
		Some([_, top, _, _]) if target.top() > top + 0.5 => [trail, trail, trail, lead],
		Some([_, top, _, _]) if target.top() < top - 0.5 => [trail, lead, trail, trail],
		_ => [lead; 4],
	};
	let [left, top, right, bottom] = springs(
		ctx,
		fx,
		id,
		[target.left(), target.top(), target.right(), target.bottom()],
		response,
		0.8,
	);
	Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
}

/// A rect whose edges all spring to `target`, for things that move to a new slot.
pub fn spring_rect(ctx: &Context, fx: Fx, id: Id, target: Rect) -> Rect {
	let [left, top, right, bottom] = springs(
		ctx,
		fx,
		id,
		[target.left(), target.top(), target.right(), target.bottom()],
		[0.24; 4],
		0.86,
	);
	Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
}

/// Moves everything painted since `mark` for `target` so it shows at `shown` instead.
pub fn place_since(ui: &Ui, mark: egui::layers::ShapeIdx, target: Rect, shown: Rect) {
	if (shown.min - target.min).length_sq() + (shown.max - target.max).length_sq() > 0.01 {
		let transform = zoom_transform(shown, target, 0.0);
		ui.ctx().graphics_mut(|graphics| {
			let list = graphics.entry(ui.layer_id());
			let end = list.next_idx();
			list.transform_after_rounding_range(mark, end, transform);
		});
	}
}

/// A list whose selected row shares one travelling highlight. `begin` reserves a paint slot
/// under the rows, the selected row calls [`glide_report`], and `finish` paints the sprung
/// highlight. Positions are kept relative to where the list began, so it scrolls with it.
pub struct GlideGroup {
	slot: egui::layers::ShapeIdx,
	origin: egui::Pos2,
	id: Id,
	fx: Fx,
}

fn glide_key(ui: &Ui) -> Id {
	Id::unique("glide-group").with(ui.layer_id())
}

impl GlideGroup {
	pub fn begin(ui: &Ui, id: Id) -> Self {
		Self::begin_fx(ui, Fx::Highlights, id)
	}

	pub fn begin_fx(ui: &Ui, fx: Fx, id: Id) -> Self {
		let origin = ui.cursor().min;
		ui.ctx()
			.data_mut(|data| data.insert_temp(glide_key(ui), (origin, None::<Rect>)));
		Self {
			slot: ui.painter().add(egui::Shape::Noop),
			origin,
			id,
			fx,
		}
	}

	pub fn finish(self, ui: &Ui, radius: u8, fill: egui::Color32) {
		let target = ui.ctx().data_mut(|data| {
			data.remove_temp::<(egui::Pos2, Option<Rect>)>(glide_key(ui))
				.and_then(|(_, rect)| rect)
		});
		if let Some(target) = target {
			let rect = glide(ui.ctx(), self.fx, self.id, target).translate(self.origin.to_vec2());
			ui.painter()
				.set(self.slot, egui::Shape::rect_filled(rect, radius, fill));
		}
	}
}

/// Hands the selected row to the enclosing [`GlideGroup`]; false when there is none and the
/// row should paint its own selection.
pub fn glide_report(ui: &Ui, rect: Rect) -> bool {
	let key = glide_key(ui);
	ui.ctx().data_mut(|data| {
		// The first selected row owns the highlight; nested selections paint their own.
		let Some((origin, None)) = data.get_temp::<(egui::Pos2, Option<Rect>)>(key) else {
			return false;
		};
		data.insert_temp(key, (origin, Some(rect.translate(-origin.to_vec2()))));
		true
	})
}

/// Entrance and exit for every floating layer. Popups, menus, tooltips, windows and modals
/// grow in from their anchor; a closed one leaves a fading ghost of its last frame, because
/// egui removes it at once. Only paint is transformed, so input lands where it always did.
#[derive(Default)]
pub(crate) struct Layers {
	opened: HashMap<LayerId, f64>,
	last: HashMap<LayerId, Snapshot>,
	ghosts: Vec<Ghost>,
	serial: u64,
	/// Where a zooming layer (the media viewer or fullscreen stream) came from while open.
	origins: HashMap<LayerId, Rect>,
	/// Which `Fx` category governs each open layer (defaults to `Fx::Popups`).
	layer_fx: HashMap<LayerId, Fx>,
	/// Submenus: +1 opens to the right of its parent menu, -1 to the left, 0 not a submenu.
	sides: HashMap<LayerId, f32>,
	/// Keyboard focus: the widget and rect it was last seen on, when Tab was last pressed,
	/// and the glide from the previous widget (start rect, start time).
	focus: Option<(Id, Rect)>,
	tabbed: f64,
	focus_glide: Option<(Rect, f64)>,
	/// Theme key and last frame's paint, kept only while a dialog (Settings) is open, which
	/// is where the theme changes. A new key crossfades from that frame to the new one.
	frame: Option<(u64, Vec<egui::epaint::ClippedShape>)>,
	crossfade: Option<(Vec<egui::epaint::ClippedShape>, f64)>,
}

#[derive(Clone)]
struct Snapshot {
	shapes: Vec<egui::epaint::ClippedShape>,
	/// Shapes before this index (egui::Modal's backdrop) fade but never scale.
	backdrop: usize,
	bounds: Rect,
	/// Shared-element zoom origin, target and subject shape range.
	zoom: Option<ZoomSnapshot>,
}

struct Ghost {
	order: Order,
	fx: Fx,
	snapshot: Snapshot,
	start: f64,
	serial: u64,
}

// ponytail: snapshots clone each open layer's paint list every frame; bigger layers skip the
// exit ghost. Cache by layer generation if profiling shows the clone.
const MAX_GHOST_SHAPES: usize = 6_000;

/// (Starting scale, entrance length in `animation_time` units) for an animated order.
fn entrance(order: Order) -> Option<(f32, f32)> {
	match order {
		Order::Foreground | Order::Middle => Some((0.96, 1.5)),
		Order::Tooltip => Some((0.97, 1.0)),
		_ => None,
	}
}

fn snapshot(
	graphics: &egui::layers::GraphicLayers,
	layer: LayerId,
	screen: Rect,
) -> Option<Snapshot> {
	let list = graphics.get(layer).filter(|list| !list.is_empty())?;
	let shapes: Vec<_> = list.all_entries().cloned().collect();
	let backdrop = shapes
		.iter()
		.position(|clipped| {
			matches!(&clipped.shape, egui::Shape::Rect(rect)
				if rect.rect.contains_rect(screen.shrink(1.0)))
		})
		.map_or(0, |index| index + 1);
	let bounds = shapes[backdrop..]
		.iter()
		.map(|clipped| clipped.shape.visual_bounding_rect())
		.filter(|rect| rect.is_finite() && rect.is_positive())
		.reduce(|a, b| a.union(b))?;
	Some(Snapshot {
		shapes,
		backdrop,
		bounds,
		zoom: None,
	})
}

/// Maps `target` onto the rect `p` of the way from `origin` to it (uniform fit scale).
fn zoom_transform(origin: Rect, target: Rect, p: f32) -> TSTransform {
	let current = Rect::from_min_max(
		origin.min.lerp(target.min, p),
		origin.max.lerp(target.max, p),
	);
	let sx = current.width() / target.width().max(1.0);
	let sy = current.height() / target.height().max(1.0);
	let scale = sx.min(sy).max(0.01);
	TSTransform::new(
		current.center().to_vec2() - target.center().to_vec2() * scale,
		scale,
	)
}

/// Menus hang off their anchor and grow from the top edge; dialogs grow from their centre.
fn anchor(snapshot: &Snapshot) -> egui::Pos2 {
	if snapshot.backdrop > 0 {
		snapshot.bounds.center()
	} else {
		snapshot.bounds.center_top()
	}
}

impl egui::Plugin for Layers {
	fn debug_name(&self) -> &'static str {
		"Layer motion"
	}

	fn on_end_pass(&mut self, ui: &mut Ui) {
		let ctx = ui.ctx().clone();
		let now = ctx.input(|input| input.time);
		let screen = ctx.content_rect();
		let mut animating = self.focus_ring(&ctx, now);
		let pages_base = scaled_time(&ctx, Fx::Pages, 1.0);
		let mut dialog = false;
		let layers: Vec<LayerId> = ctx.memory(|memory| {
			memory
				.layer_ids()
				.filter(|layer| entrance(layer.order).is_some())
				.collect()
		});
		let mut present = HashSet::new();
		for layer in layers {
			let (fx, custom_enter, target) = ctx.data_mut(|data| {
				let fx_key = Id::unique("layer-fx").with(layer);
				let fx = data.get_temp::<Fx>(fx_key).unwrap_or(Fx::Popups);
				data.remove::<Fx>(fx_key);
				let enter_key = Id::unique("layer-custom-enter").with(layer);
				let custom_enter = data.get_temp::<bool>(enter_key).unwrap_or(false);
				data.remove::<bool>(enter_key);
				let target_key = Id::unique("zoom-target").with(layer);
				let target = data.get_temp::<ZoomSubject>(target_key);
				data.remove::<ZoomSubject>(target_key);
				(fx, custom_enter, target)
			});
			let base = scaled_time(&ctx, fx, 1.0);
			if base <= 0.0 {
				self.opened.remove(&layer);
				self.origins.remove(&layer);
				self.sides.remove(&layer);
				self.last.remove(&layer);
				self.layer_fx.remove(&layer);
				if pages_base > 0.0 {
					dialog |= ctx.graphics(|graphics| {
						snapshot(graphics, layer, screen).is_some_and(|snap| snap.backdrop > 0)
					});
				}
				continue;
			}
			let Some(mut snapshot) = ctx.graphics(|graphics| snapshot(graphics, layer, screen))
			else {
				continue;
			};
			present.insert(layer);
			self.layer_fx.insert(layer, fx);
			dialog |= snapshot.backdrop > 0;
			let start = *self.opened.entry(layer).or_insert(now);
			if start == now
				&& target.is_some()
				&& let Some((origin, at, origin_fx)) = ctx.data_mut(|data| {
					let key = Id::unique("zoom-origin");
					let origin = data.get_temp::<(Rect, f64, Fx)>(key);
					data.remove::<(Rect, f64, Fx)>(key);
					origin
				})
				&& origin_fx == fx
				&& now - at < 0.6
			{
				self.origins.insert(layer, origin);
			}
			let total_shapes = snapshot.shapes.len();
			snapshot.zoom = self
				.origins
				.get(&layer)
				.copied()
				.zip(target)
				.map(|(origin, subj)| {
					let range_start = subj.start.max(snapshot.backdrop).min(total_shapes);
					let range_end = subj.end.max(range_start).min(total_shapes);
					ZoomSnapshot {
						origin,
						target: subj.target,
						start: range_start,
						end: range_end,
					}
				});
			// A menu that opens flush against the side of one already open is its submenu,
			// so it slides out of that edge instead of dropping down.
			let bounds = snapshot.bounds;
			let last = &self.last;
			let side = *self.sides.entry(layer).or_insert_with(|| {
				if start != now {
					return 0.0;
				}
				last.iter()
					.filter(|(other, _)| **other != layer && other.order == layer.order)
					.map(|(_, parent)| parent.bounds)
					.filter(|parent| parent.y_range().intersects(bounds.y_range()))
					.find_map(|parent| {
						if (bounds.left() - parent.right()).abs() < 12.0 {
							Some(1.0)
						} else if (parent.left() - bounds.right()).abs() < 12.0 {
							Some(-1.0)
						} else {
							None
						}
					})
					.unwrap_or(0.0)
			});
			if !custom_enter {
				let (from, length) = entrance(layer.order).unwrap_or((1.0, 1.0));
				let length = if snapshot.zoom.is_some() { 1.6 } else { length };
				let t = ((now - start) as f32 / (base * length)).clamp(0.0, 1.0);
				if t < 1.0 {
					animating = true;
					let eased = expo_out(t);
					if let Some(zoom) = snapshot.zoom {
						let transform = zoom_transform(zoom.origin, zoom.target, eased);
						let chrome_alpha = expo_out(((t - 0.12) / 0.88).clamp(0.0, 1.0));
						ctx.graphics_mut(|graphics| {
							let list = graphics.entry(layer);
							let end = list.next_idx();
							let z_start = zoom.start.min(end.0);
							let z_end = zoom.end.min(end.0);
							if z_start < z_end {
								list.transform_after_rounding_range(
									egui::layers::ShapeIdx(z_start),
									egui::layers::ShapeIdx(z_end),
									transform,
								);
							}
							for index in (snapshot.backdrop..z_start).chain(z_end..end.0) {
								list.mutate_shape(egui::layers::ShapeIdx(index), |slot| {
									fade_shape(&mut slot.shape, chrome_alpha);
								});
							}
						});
					} else {
						let scale = egui::lerp(from..=1.0, eased);
						let rise = if snapshot.backdrop > 0 { 8.0 } else { -4.0 } * (1.0 - eased);
						let transform = if side != 0.0 {
							let edge = if side > 0.0 {
								bounds.left_center()
							} else {
								bounds.right_center()
							};
							TSTransform::new(
								edge.to_vec2() * (1.0 - scale)
									+ egui::vec2(-8.0 * side * (1.0 - eased), 0.0),
								scale,
							)
						} else {
							TSTransform::new(
								anchor(&snapshot).to_vec2() * (1.0 - scale) + egui::vec2(0.0, rise),
								scale,
							)
						};
						ctx.graphics_mut(|graphics| {
							let list = graphics.entry(layer);
							let end = list.next_idx();
							let first = egui::layers::ShapeIdx(snapshot.backdrop);
							list.transform_after_rounding_range(first, end, transform);
						});
					}
				}
			}
			if snapshot.shapes.len() <= MAX_GHOST_SHAPES {
				self.last.insert(layer, snapshot);
			} else {
				self.last.remove(&layer);
			}
		}
		let gone: Vec<LayerId> = self
			.opened
			.keys()
			.filter(|layer| !present.contains(layer))
			.copied()
			.collect();
		for layer in gone {
			self.opened.remove(&layer);
			self.origins.remove(&layer);
			self.sides.remove(&layer);
			let fx = self.layer_fx.remove(&layer).unwrap_or(Fx::Popups);
			if scaled_time(&ctx, fx, 1.0) > 0.0
				&& let Some(snapshot) = self.last.remove(&layer)
			{
				self.serial += 1;
				self.ghosts.push(Ghost {
					order: layer.order,
					fx,
					snapshot,
					start: now,
					serial: self.serial,
				});
			} else {
				self.last.remove(&layer);
			}
		}
		// Exits are quicker than entrances.
		self.ghosts.retain(|ghost| {
			let base = scaled_time(&ctx, ghost.fx, 1.0);
			let exit = f64::from(
				base * if ghost.snapshot.zoom.is_some() {
					1.1
				} else {
					0.9
				},
			);
			exit > 0.0 && now - ghost.start < exit
		});
		for ghost in &self.ghosts {
			animating = true;
			let base = scaled_time(&ctx, ghost.fx, 1.0);
			let exit = f64::from(
				base * if ghost.snapshot.zoom.is_some() {
					1.1
				} else {
					0.9
				},
			);
			let raw = ((now - ghost.start) / exit).clamp(0.0, 1.0) as f32;
			let t = expo_out(raw);
			// Not in the area order, so egui paints it after the live layers of its order.
			let layer = LayerId::new(ghost.order, Id::unique(("melon-ghost", ghost.serial)));
			ctx.graphics_mut(|graphics| {
				let list = graphics.entry(layer);
				if let Some(zoom) = ghost.snapshot.zoom {
					let transform = zoom_transform(zoom.origin, zoom.target, 1.0 - t);
					let backdrop_alpha = (1.0 - t).clamp(0.0, 1.0);
					let subject_alpha = (1.0 - raw * raw).clamp(0.0, 1.0);
					let chrome_alpha = (1.0 - t * 2.0).clamp(0.0, 1.0);
					for (index, clipped) in ghost.snapshot.shapes.iter().enumerate() {
						let mut clipped = clipped.clone();
						if index < ghost.snapshot.backdrop {
							fade_shape(&mut clipped.shape, backdrop_alpha);
						} else if (zoom.start..zoom.end).contains(&index) {
							fade_shape(&mut clipped.shape, subject_alpha);
							clipped.clip_rect = transform.mul_rect(clipped.clip_rect);
							clipped.transform_after_tessellation =
								transform * clipped.transform_after_tessellation;
						} else if chrome_alpha > 0.01 {
							fade_shape(&mut clipped.shape, chrome_alpha);
						} else {
							continue;
						}
						let idx = list.add(clipped.clip_rect, egui::Shape::Noop);
						list.mutate_shape(idx, |slot| *slot = clipped);
					}
				} else {
					let scale = 1.0 - 0.03 * t;
					let transform =
						TSTransform::new(anchor(&ghost.snapshot).to_vec2() * (1.0 - scale), scale);
					for (index, clipped) in ghost.snapshot.shapes.iter().enumerate() {
						let mut clipped = clipped.clone();
						fade_shape(&mut clipped.shape, 1.0 - t);
						if index >= ghost.snapshot.backdrop {
							clipped.clip_rect = transform.mul_rect(clipped.clip_rect);
							clipped.transform_after_tessellation =
								transform * clipped.transform_after_tessellation;
						}
						let idx = list.add(clipped.clip_rect, egui::Shape::Noop);
						list.mutate_shape(idx, |slot| *slot = clipped);
					}
				}
			});
		}
		if pages_base <= 0.0 {
			self.frame = None;
			self.crossfade = None;
		} else {
			animating |= self.theme_crossfade(&ctx, now, pages_base, dialog);
		}
		animating |= paint_overlay(&ctx, now);
		if animating {
			ctx.request_repaint();
		}
	}
}

impl Layers {
	/// Fades last frame's paint out over this one when the theme, preset or accent changes.
	fn theme_crossfade(&mut self, ctx: &Context, now: f64, base: f32, dialog: bool) -> bool {
		let colors = crate::design::palette_for(ctx);
		let key = [
			colors.chat,
			colors.sidebar,
			colors.raised,
			colors.text,
			colors.accent,
		]
		.iter()
		.flat_map(|color| color.to_array())
		.fold(ctx.theme() as u64, |hash, byte| {
			hash.wrapping_mul(31) ^ u64::from(byte)
		});
		if let Some((old, shapes)) = self.frame.take()
			&& old != key
		{
			self.crossfade = Some((shapes, now));
		}
		// ponytail: clones the whole frame each pass while a dialog is open; theme changes made
		// elsewhere (the OS switching dark mode) snap. Keep it dialog-only unless that matters.
		self.frame = dialog.then(|| {
			let ids: Vec<LayerId> = ctx.memory(|memory| memory.layer_ids().collect());
			ctx.graphics(|graphics| {
				let mut shapes = Vec::new();
				for order in [
					Order::Background,
					Order::Middle,
					Order::Foreground,
					Order::Tooltip,
				] {
					let background = (order == Order::Background).then(LayerId::background);
					for layer in
						background
							.into_iter()
							.chain(ids.iter().copied().filter(|layer| {
								layer.order == order && *layer != LayerId::background()
							})) {
						if let Some(list) = graphics.get(layer) {
							shapes.extend(list.all_entries().cloned());
						}
					}
				}
				(key, shapes)
			})
		});
		let Some((shapes, start)) = &self.crossfade else {
			return false;
		};
		let t = ((now - start) as f32 / (base * 1.4)).clamp(0.0, 1.0);
		if t >= 1.0 {
			self.crossfade = None;
			return false;
		}
		let opacity = 1.0 - t * t * (3.0 - 2.0 * t);
		ctx.graphics_mut(|graphics| {
			let list = graphics.entry(LayerId::new(Order::Debug, Id::unique("theme-crossfade")));
			for clipped in shapes {
				let mut clipped = clipped.clone();
				fade_shape(&mut clipped.shape, opacity);
				let idx = list.add(clipped.clip_rect, egui::Shape::Noop);
				list.mutate_shape(idx, |slot| *slot = clipped);
			}
		});
		true
	}

	/// When Tab moves focus, a ring travels from the old widget to the new one, then fades;
	/// the widget's own focus ring is what stays. Returns whether it is still moving.
	fn focus_ring(&mut self, ctx: &Context, now: f64) -> bool {
		if !on(ctx, Fx::Highlights) {
			self.focus_glide = None;
			return false;
		}
		if ctx.input(|input| input.key_pressed(egui::Key::Tab)) {
			self.tabbed = now;
		}
		let focused = ctx
			.memory(|memory| memory.focused())
			.and_then(|id| Some((id, ctx.read_response(id)?.rect)));
		let Some((id, to)) = focused else {
			self.focus = None;
			self.focus_glide = None;
			return false;
		};
		match self.focus {
			Some((old, from)) if old != id && now - self.tabbed < 0.5 => {
				self.focus_glide = Some((from, now));
			}
			_ => {}
		}
		self.focus = Some((id, to));
		let Some((from, start)) = self.focus_glide else {
			return false;
		};
		let move_dur = f64::from(duration(ctx, Fx::Highlights, 0.18));
		let hold_dur = f64::from(duration(ctx, Fx::Highlights, 0.12));
		let fade_dur = f64::from(duration(ctx, Fx::Highlights, 0.16));
		let age = now - start;
		if move_dur <= 0.0 || age > move_dur + hold_dur + fade_dur {
			self.focus_glide = None;
			return false;
		}
		let t = expo_out((age / move_dur) as f32);
		let rect =
			Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t)).expand(2.0);
		let fade = 1.0 - ((age - move_dur - hold_dur) / fade_dur).clamp(0.0, 1.0) as f32;
		let accent = crate::design::palette_for(ctx).accent;
		ctx.graphics_mut(|graphics| {
			graphics
				.entry(LayerId::new(Order::Tooltip, Id::unique("focus-glide")))
				.add(
					Rect::EVERYTHING,
					egui::Shape::rect_stroke(
						rect,
						8,
						egui::Stroke::new(2.0, accent.gamma_multiply(fade)),
						egui::StrokeKind::Outside,
					),
				);
		});
		true
	}
}

fn fade_shape(shape: &mut egui::Shape, opacity: f32) {
	match shape {
		egui::Shape::Text(text) => text.opacity_factor *= opacity,
		egui::Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| fade_shape(s, opacity)),
		_ => egui::epaint::shape_transform::adjust_colors(shape, move |color| {
			if *color != egui::Color32::PLACEHOLDER {
				*color = color.gamma_multiply(opacity);
			}
		}),
	}
}

/// Registers the layer motion once per context.
pub(crate) fn install(ctx: &Context) {
	ctx.add_plugin(Layers::default());
}

// ---------------------------------------------------------------------------
// Generic foreground overlay: flying sprites, radial spark bursts, exit pills
// ---------------------------------------------------------------------------

const OVERLAY_KEY: &str = "motion-overlay-state";
const MAX_OVERLAY_FLIGHTS: usize = 24;
const MAX_OVERLAY_BURSTS: usize = 24;
const MAX_OVERLAY_EXITS: usize = 24;
const MAX_OVERLAY_TARGETS: usize = 512;
const MAX_OVERLAY_IMPACTS: usize = 256;

/// Smooth ease-out with subtle terminal overshoot (`0.0` at `t=0`, `1.0` at `t=1`).
pub fn ease_out_back(t: f32, overshoot: f32) -> f32 {
	let t = t.clamp(0.0, 1.0);
	let c1 = overshoot.max(0.0);
	let c3 = c1 + 1.0;
	let x = t - 1.0;
	1.0 + c3 * x * x * x + c1 * x * x
}

/// Evaluates a 2D cubic Bezier curve at parameter `t`.
pub fn cubic_bezier(
	p0: egui::Pos2,
	p1: egui::Pos2,
	p2: egui::Pos2,
	p3: egui::Pos2,
	t: f32,
) -> egui::Pos2 {
	let inv = 1.0 - t;
	let inv2 = inv * inv;
	let inv3 = inv2 * inv;
	let t2 = t * t;
	let t3 = t2 * t;
	(p0.to_vec2() * inv3
		+ p1.to_vec2() * (3.0 * inv2 * t)
		+ p2.to_vec2() * (3.0 * inv * t2)
		+ p3.to_vec2() * t3)
		.to_pos2()
}

/// Nearest point on the boundary of `viewport` to `point`.
/// Points outside `viewport` clamp to its boundary; points inside project to the closest edge.
pub fn nearest_edge_point(viewport: Rect, point: egui::Pos2) -> egui::Pos2 {
	if !viewport.is_positive() {
		return point;
	}
	if !viewport.contains(point) {
		return viewport.clamp(point);
	}
	let d_top = (point.y - viewport.top()).abs();
	let d_bottom = (viewport.bottom() - point.y).abs();
	let d_left = (point.x - viewport.left()).abs();
	let d_right = (viewport.right() - point.x).abs();
	let min_d = d_top.min(d_bottom).min(d_left).min(d_right);
	if (min_d - d_top).abs() <= f32::EPSILON {
		egui::pos2(point.x, viewport.top())
	} else if (min_d - d_bottom).abs() <= f32::EPSILON {
		egui::pos2(point.x, viewport.bottom())
	} else if (min_d - d_left).abs() <= f32::EPSILON {
		egui::pos2(viewport.left(), point.y)
	} else {
		egui::pos2(viewport.right(), point.y)
	}
}

/// Evaluated screen-space pose of a flying sprite at normalized progress `t` in `0.0..=1.0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyPose {
	pub center: egui::Pos2,
	pub size: egui::Vec2,
	pub angle: f32,
	pub alpha: f32,
}

/// Evaluates a smooth cubic Bezier arc between `from` and `to`:
/// - slight overshoot on visible landing (`ease_out_back`), smooth ease-out when fading off-screen,
/// - mid-flight scale boost up to `peak_scale` (~1.35x) then back down to target size,
/// - subtle rotation tilt peaking mid-flight and landing dead-level (`0.0` rad).
pub fn eval_fly_arc(
	from: Rect,
	to: Rect,
	t: f32,
	peak_scale: f32,
	max_tilt: f32,
	fade_out: bool,
) -> FlyPose {
	let t = t.clamp(0.0, 1.0);
	let p0 = from.center();
	let p3 = to.center();
	let delta = p3 - p0;
	let dist = delta.length().max(1.0);
	let lift = (dist * 0.26).clamp(26.0, 118.0);
	let mut perp = egui::vec2(-delta.y / dist, delta.x / dist);
	if perp.y > 0.0 {
		perp = -perp;
	}
	if perp.x.abs() < 0.15 && delta.x.abs() < 12.0 {
		perp = egui::vec2(if p0.x > p3.x { -0.5 } else { 0.5 }, -0.866);
	}
	let p1 = p0 + delta * 0.28 + egui::vec2(0.0, -lift) + perp * (lift * 0.22);
	let p2 = p0 + delta * 0.78 + egui::vec2(0.0, -lift * 0.52) + perp * (lift * 0.10);
	let u = if fade_out {
		expo_out(t)
	} else {
		ease_out_back(t, 0.78)
	};
	let center = cubic_bezier(p0, p1, p2, p3, u);
	let smooth = t * t * (3.0 - 2.0 * t);
	let base_size = egui::vec2(
		egui::lerp(from.width()..=to.width(), smooth),
		egui::lerp(from.height()..=to.height(), smooth),
	);
	let boost = 1.0
		+ (peak_scale - 1.0).max(0.0) * (std::f32::consts::PI * t).sin().max(0.0).powf(0.85);
	let size = base_size * boost;
	let dir = if delta.x >= 0.0 { 1.0 } else { -1.0 };
	let angle = dir * max_tilt * (std::f32::consts::PI * t).sin() * (1.0 - 0.35 * t);
	let alpha = if fade_out {
		let fade_t = ((t - 0.42) / 0.58).clamp(0.0, 1.0);
		1.0 - fade_t * fade_t * (3.0 - 2.0 * fade_t)
	} else {
		1.0
	};
	FlyPose {
		center,
		size,
		angle,
		alpha,
	}
}

/// Artwork painted by a foreground flying sprite or exiting pill ghost.
#[derive(Clone, Debug)]
pub enum FlySprite {
	/// Textured sprite (Twemoji atlas cell or custom emoji texture) with UV coordinates.
	Texture {
		texture: egui::TextureId,
		uv: Rect,
		tint: egui::Color32,
	},
	/// Fallback glyph painted when no raster texture is ready.
	Text { text: String, color: egui::Color32 },
}

impl FlySprite {
	/// Resolves an optional `egui::Image` into a ready textured sprite, falling back to text.
	pub fn from_image(
		ctx: &Context,
		image: Option<&egui::Image<'_>>,
		fallback_text: &str,
		fallback_color: egui::Color32,
	) -> Self {
		if let Some(image) = image
			&& let Ok(egui::load::TexturePoll::Ready { texture }) =
				image.load_for_size(ctx, egui::Vec2::splat(32.0))
		{
			let opts = image.image_options();
			return Self::Texture {
				texture: texture.id,
				uv: opts.uv,
				tint: opts.tint,
			};
		}
		Self::Text {
			text: fallback_text.to_owned(),
			color: fallback_color,
		}
	}
}

/// Specification for launching a foreground flying sprite.
#[derive(Clone, Debug)]
pub struct FlySpec {
	pub fx: Fx,
	/// Primary target key tracked dynamically each frame (e.g. reaction chip id).
	pub target: Id,
	/// Optional fallback target key when `target` has not been laid out yet (e.g. row slot).
	pub fallback_target: Option<Id>,
	/// Optional viewport key used to aim at the nearest viewport edge when off-screen.
	pub viewport: Option<Id>,
	/// Starting screen rect (e.g. clicked emoji picker cell or quick-react button).
	pub from: Rect,
	/// Fallback destination rect if neither `target` nor `fallback_target` is visible yet.
	pub default_to: Rect,
	/// Artwork carried across the foreground layer.
	pub sprite: FlySprite,
	/// Accent color for the impact spark burst.
	pub burst_color: egui::Color32,
	/// Base flight duration in seconds (scaled by [`speed`]).
	pub duration: f32,
	/// Peak mid-flight scale multiplier (e.g. `1.35`).
	pub peak_scale: f32,
	/// Maximum rotation tilt in radians (e.g. `0.24`).
	pub max_tilt: f32,
	/// Whether landing on a visible target spawns a foreground radial spark burst.
	pub burst_on_impact: bool,
}

/// Specification for a foreground radial spark/particle burst.
#[derive(Clone, Copy, Debug)]
pub struct BurstSpec {
	pub fx: Fx,
	pub center: egui::Pos2,
	pub radius: f32,
	pub color: egui::Color32,
	pub duration: f32,
}

/// Specification for a foreground shrink+fade exiting reaction pill ghost.
#[derive(Clone, Debug)]
pub struct ExitPillSpec {
	pub fx: Fx,
	pub rect: Rect,
	pub corner_radius: f32,
	pub fill: egui::Color32,
	pub stroke: egui::Stroke,
	pub sprite: FlySprite,
	pub count_text: String,
	pub text_color: egui::Color32,
}

#[derive(Clone)]
struct ActiveFlight {
	spec: FlySpec,
	start: f64,
	last_to: Rect,
}

#[derive(Clone, Copy)]
struct ActiveBurst {
	spec: BurstSpec,
	start: f64,
}

#[derive(Clone)]
struct ActiveExitPill {
	spec: ExitPillSpec,
	start: f64,
}

#[derive(Clone, Default)]
struct OverlayState {
	targets: HashMap<Id, (u64, Rect)>,
	viewports: HashMap<Id, (u64, Rect)>,
	flights: Vec<ActiveFlight>,
	bursts: Vec<ActiveBurst>,
	exit_pills: Vec<ActiveExitPill>,
	impacts: HashMap<Id, u64>,
}

/// Reports the current frame's screen rect for an animation target (no-op when `fx` is off).
pub fn report_target(ctx: &Context, fx: Fx, key: Id, rect: Rect) {
	if !on(ctx, fx) || !rect.is_finite() {
		return;
	}
	let frame = ctx.cumulative_frame_nr();
	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		if state.targets.len() >= MAX_OVERLAY_TARGETS && !state.targets.contains_key(&key) {
			state
				.targets
				.retain(|_, (seen, _)| frame.saturating_sub(*seen) <= 2);
		}
		state.targets.insert(key, (frame, rect));
	});
}

/// Reports the current frame's scroll viewport rect for off-screen target edge clamping.
pub fn report_viewport(ctx: &Context, fx: Fx, key: Id, rect: Rect) {
	if !on(ctx, fx) || !rect.is_finite() {
		return;
	}
	let frame = ctx.cumulative_frame_nr();
	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		state.viewports.insert(key, (frame, rect));
	});
}

/// Spawns a foreground flying sprite. No-op when `spec.fx` is disabled.
pub fn spawn_fly(ctx: &Context, spec: FlySpec) {
	if !on(ctx, spec.fx) || spec.duration <= 0.0 {
		return;
	}
	let now = ctx.input(|input| input.time);
	let frame = ctx.cumulative_frame_nr();
	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		let live = state
			.targets
			.get(&spec.target)
			.filter(|(seen, _)| frame.saturating_sub(*seen) <= 1)
			.or_else(|| {
				spec.fallback_target
					.and_then(|fb| state.targets.get(&fb))
					.filter(|(seen, _)| frame.saturating_sub(*seen) <= 1)
			})
			.map(|(_, rect)| *rect);
		let last_to = live.unwrap_or(spec.default_to);
		if state.flights.len() >= MAX_OVERLAY_FLIGHTS {
			state.flights.remove(0);
		}
		state.flights.push(ActiveFlight {
			spec,
			start: now,
			last_to,
		});
	});
	ctx.request_repaint();
}

/// Spawns a foreground radial spark/particle burst. No-op when `spec.fx` is disabled.
pub fn spawn_burst(ctx: &Context, spec: BurstSpec) {
	if !on(ctx, spec.fx) || spec.duration <= 0.0 {
		return;
	}
	let now = ctx.input(|input| input.time);
	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		if state.bursts.len() >= MAX_OVERLAY_BURSTS {
			state.bursts.remove(0);
		}
		state.bursts.push(ActiveBurst { spec, start: now });
	});
	ctx.request_repaint();
}

/// Spawns a foreground shrink+fade exiting pill ghost. No-op when `spec.fx` is disabled.
pub fn spawn_exit_pill(ctx: &Context, spec: ExitPillSpec) {
	if !on(ctx, spec.fx) || !spec.rect.is_positive() {
		return;
	}
	let now = ctx.input(|input| input.time);
	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		if state.exit_pills.len() >= MAX_OVERLAY_EXITS {
			state.exit_pills.remove(0);
		}
		state.exit_pills.push(ActiveExitPill { spec, start: now });
	});
	ctx.request_repaint();
}

/// Whether a flying sprite targeting `target` is still in flight on `ctx`.
pub fn is_fly_in_flight(ctx: &Context, target: Id) -> bool {
	let now = ctx.input(|input| input.time);
	// Read the flight out under the data lock, then ask for its duration outside of it:
	// `duration` reads context data and the context lock is not re-entrant.
	let flight = ctx.data_mut(|data| {
		data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY))
			.flights
			.iter()
			.find(|flight| flight.spec.target == target)
			.map(|flight| (flight.spec.fx, flight.spec.duration, flight.start))
	});
	let Some((fx, base, start)) = flight else {
		return false;
	};
	let dur = f64::from(duration(ctx, fx, base));
	dur > 0.0 && now - start < dur
}

/// Monotonic impact counter for `target`, incremented when a flying sprite lands on it.
pub fn impact_count(ctx: &Context, target: Id) -> u64 {
	ctx.data_mut(|data| {
		data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY))
			.impacts
			.get(&target)
			.copied()
			.unwrap_or(0)
	})
}

/// Whether any foreground flight, particle burst or exit pill is currently active.
pub fn has_active_overlay(ctx: &Context) -> bool {
	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		!state.flights.is_empty() || !state.bursts.is_empty() || !state.exit_pills.is_empty()
	})
}

fn blend_color(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
	let t = t.clamp(0.0, 1.0);
	let lerp_u8 = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
	egui::Color32::from_rgba_unmultiplied(
		lerp_u8(a.r(), b.r()),
		lerp_u8(a.g(), b.g()),
		lerp_u8(a.b(), b.b()),
		lerp_u8(a.a(), b.a()),
	)
}

fn paint_fly_sprite(painter: &egui::Painter, sprite: &FlySprite, pose: FlyPose) {
	if pose.alpha <= 0.01 || pose.size.x <= 0.5 || pose.size.y <= 0.5 {
		return;
	}
	match sprite {
		FlySprite::Texture { texture, uv, tint } => {
			let rect = Rect::from_center_size(pose.center, pose.size);
			let tint = tint.gamma_multiply(pose.alpha);
			let mut mesh = egui::Mesh::with_texture(*texture);
			mesh.add_rect_with_uv(rect, *uv, tint);
			if pose.angle.abs() > 1e-4 {
				mesh.rotate(egui::emath::Rot2::from_angle(pose.angle), pose.center);
			}
			painter.add(egui::Shape::mesh(mesh));
		}
		FlySprite::Text { text, color } => {
			let color = color.gamma_multiply(pose.alpha);
			let galley = painter.layout_no_wrap(
				text.clone(),
				egui::FontId::proportional((pose.size.y * 0.78).max(11.0)),
				color,
			);
			let rot = egui::emath::Rot2::from_angle(pose.angle);
			let mut shape = egui::epaint::TextShape::new(
				pose.center - rot * (galley.size() * 0.5),
				galley,
				color,
			);
			shape.angle = pose.angle;
			painter.add(egui::Shape::Text(shape));
		}
	}
}

fn paint_radial_burst(painter: &egui::Painter, spec: &BurstSpec, t: f32) {
	let t = t.clamp(0.0, 1.0);
	let out = expo_out(t);
	let ring_alpha = 0.42 * (1.0 - t) * (1.0 - t);
	if ring_alpha > 0.01 {
		painter.circle_stroke(
			spec.center,
			spec.radius + 11.0 * out,
			egui::Stroke::new(1.5 * (1.0 - t * 0.6), spec.color.gamma_multiply(ring_alpha)),
		);
	}
	let light = blend_color(spec.color, egui::Color32::WHITE, 0.45);
	const PARTICLES: usize = 10;
	for i in 0..PARTICLES {
		let angle = i as f32 * std::f32::consts::TAU / PARTICLES as f32 + 0.24;
		let dir = egui::vec2(angle.cos(), angle.sin());
		let alpha = (1.0 - t * t).clamp(0.0, 1.0);
		if i % 2 == 0 {
			// Crisp glowing dot.
			let dist = spec.radius + (16.0 + (i % 3) as f32 * 2.5) * out;
			let size = (2.7 * (1.0 - t * 0.85)).max(0.4);
			painter.circle_filled(
				spec.center + dir * dist,
				size,
				spec.color.gamma_multiply(alpha),
			);
		} else {
			// Sleek tapered radial spark streak.
			let head = spec.radius + 22.0 * out;
			let tail = (head - 6.5 * (1.0 - t * 0.65)).max(spec.radius);
			painter.line_segment(
				[spec.center + dir * tail, spec.center + dir * head],
				egui::Stroke::new(
					(1.8 * (1.0 - t * 0.7)).max(0.5),
					light.gamma_multiply(alpha),
				),
			);
		}
	}
}

fn paint_exit_pill(painter: &egui::Painter, spec: &ExitPillSpec, t: f32) {
	let eased = expo_out(t.clamp(0.0, 1.0));
	let alpha = (1.0 - eased).clamp(0.0, 1.0);
	if alpha <= 0.01 {
		return;
	}
	let scale = egui::lerp(1.0..=0.58, eased);
	let center = spec.rect.center() + egui::vec2(0.0, 3.0 * eased);
	let rect = Rect::from_center_size(center, spec.rect.size() * scale);
	let stroke = egui::Stroke::new(spec.stroke.width, spec.stroke.color.gamma_multiply(alpha));
	painter.rect(
		rect,
		spec.corner_radius * scale,
		spec.fill.gamma_multiply(alpha),
		stroke,
		egui::StrokeKind::Inside,
	);
	let emoji_size = 18.0 * scale;
	let padding = 8.0 * scale;
	let emoji_center = egui::pos2(rect.left() + padding + emoji_size * 0.5, rect.center().y);
	paint_fly_sprite(
		painter,
		&spec.sprite,
		FlyPose {
			center: emoji_center,
			size: egui::Vec2::splat(emoji_size),
			angle: 0.0,
			alpha,
		},
	);
	if !spec.count_text.is_empty() {
		let color = spec.text_color.gamma_multiply(alpha);
		let galley = painter.layout_no_wrap(
			spec.count_text.clone(),
			egui::FontId::proportional((13.0 * scale).max(8.0)),
			color,
		);
		let pos = egui::pos2(
			rect.right() - padding - galley.size().x,
			rect.center().y - galley.size().y * 0.5,
		);
		painter.galley(pos, galley, color);
	}
}

/// Advances and paints all active foreground overlay items onto `Order::Foreground`.
/// Returns `true` iff at least one item is still animating (0% idle CPU when empty).
fn paint_overlay(ctx: &Context, now: f64) -> bool {
	let frame = ctx.cumulative_frame_nr();
	let screen = ctx.content_rect();
	// Snapshot the gating and speed before taking the data lock: context accessors are not
	// re-entrant, so the overlay must not call back into `ctx` while it holds `ctx.data_mut`.
	let prefs = published(ctx);
	let rate = prefs.settings.speed();
	let still = ctx.global_style().animation_time <= 0.0 || reduce_motion_env();
	let duration_of = |fx: Fx, base: f32| -> f64 {
		if still || !prefs.enabled || !prefs.settings.enabled(fx) || base <= 0.0 {
			0.0
		} else {
			f64::from(base / rate)
		}
	};
	let mut animating = false;
	let mut flights_to_draw: Vec<(FlySprite, FlyPose, f32)> = Vec::new();
	let mut bursts_to_draw: Vec<(BurstSpec, f32)> = Vec::new();
	let mut exits_to_draw: Vec<(ExitPillSpec, f32)> = Vec::new();

	ctx.data_mut(|data| {
		let state = data.get_temp_mut_or_default::<OverlayState>(Id::unique(OVERLAY_KEY));
		if state.flights.is_empty() && state.bursts.is_empty() && state.exit_pills.is_empty() {
			return;
		}
		// Split the fields so the flight closure can read targets and viewports while the
		// flight list itself is mutably borrowed.
		let OverlayState {
			targets,
			viewports,
			flights,
			bursts,
			exit_pills,
			impacts,
		} = state;
		let mut newly_landed_bursts: Vec<ActiveBurst> = Vec::new();
		let mut landed_impacts: Vec<Id> = Vec::new();
		flights.retain_mut(|flight| {
			let dur = duration_of(flight.spec.fx, flight.spec.duration);
			if dur <= 0.0 {
				return false;
			}
			let live_target = targets
				.get(&flight.spec.target)
				.filter(|(seen, _)| *seen == frame)
				.or_else(|| {
					flight
						.spec
						.fallback_target
						.and_then(|fb| targets.get(&fb))
						.filter(|(seen, _)| *seen == frame)
				})
				.map(|(_, rect)| *rect);
			let (to, offscreen) = match live_target {
				Some(rect) => {
					flight.last_to = rect;
					(rect, false)
				}
				None => {
					let viewport = flight
						.spec
						.viewport
						.and_then(|id| viewports.get(&id))
						.filter(|(seen, _)| frame.saturating_sub(*seen) <= 1)
						.map_or(screen, |(_, rect)| *rect);
					let edge = nearest_edge_point(viewport, flight.last_to.center());
					(Rect::from_center_size(edge, flight.last_to.size()), true)
				}
			};
			let t = ((now - flight.start) / dur) as f32;
			if t >= 1.0 {
				if !offscreen {
					landed_impacts.push(flight.spec.target);
					if flight.spec.burst_on_impact {
						newly_landed_bursts.push(ActiveBurst {
							spec: BurstSpec {
								fx: flight.spec.fx,
								center: to.center(),
								radius: to.height().max(22.0) * 0.56,
								color: flight.spec.burst_color,
								duration: 0.28,
							},
							start: now,
						});
					}
					animating = true;
				}
				return false;
			}
			let pose = eval_fly_arc(
				flight.spec.from,
				to,
				t,
				flight.spec.peak_scale,
				flight.spec.max_tilt,
				offscreen,
			);
			let lift_shadow = (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin();
			flights_to_draw.push((flight.spec.sprite.clone(), pose, lift_shadow));
			animating = true;
			true
		});
		for target in landed_impacts {
			if impacts.len() >= MAX_OVERLAY_IMPACTS && !impacts.contains_key(&target) {
				impacts.clear();
			}
			let entry = impacts.entry(target).or_insert(0);
			*entry = entry.wrapping_add(1);
		}
		for burst in newly_landed_bursts {
			if bursts.len() >= MAX_OVERLAY_BURSTS {
				bursts.remove(0);
			}
			bursts.push(burst);
		}

		bursts.retain(|burst| {
			let dur = duration_of(burst.spec.fx, burst.spec.duration);
			if dur <= 0.0 {
				return false;
			}
			let t = ((now - burst.start) / dur) as f32;
			if t >= 1.0 {
				return false;
			}
			bursts_to_draw.push((burst.spec, t));
			animating = true;
			true
		});

		exit_pills.retain(|pill| {
			let dur = duration_of(pill.spec.fx, 0.14);
			if dur <= 0.0 {
				return false;
			}
			let t = ((now - pill.start) / dur) as f32;
			if t >= 1.0 {
				return false;
			}
			exits_to_draw.push((pill.spec.clone(), t));
			animating = true;
			true
		});
	});

	if flights_to_draw.is_empty() && bursts_to_draw.is_empty() && exits_to_draw.is_empty() {
		return animating;
	}
	// Painted outside `memory.layer_ids()`, so egui draws it above live `Order::Foreground`
	// popups and `Layers` never treats it as an entering/ghosting popup.
	let painter = egui::Painter::new(
		ctx.clone(),
		LayerId::new(Order::Foreground, Id::unique("melon-motion-overlay")),
		Rect::EVERYTHING,
	);
	for (spec, t) in &exits_to_draw {
		paint_exit_pill(&painter, spec, *t);
	}
	for (spec, t) in &bursts_to_draw {
		paint_radial_burst(&painter, spec, *t);
	}
	for (sprite, pose, lift_shadow) in &flights_to_draw {
		let shadow_alpha = 0.20 * lift_shadow * pose.alpha;
		if shadow_alpha > 0.01 {
			painter.circle_filled(
				pose.center + egui::vec2(0.0, 4.0 + 4.0 * lift_shadow),
				(pose.size.x * 0.34).max(4.0),
				egui::Color32::from_black_alpha((shadow_alpha * 255.0) as u8),
			);
		}
		paint_fly_sprite(&painter, sprite, *pose);
	}
	animating
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A popup grows in on its first frames and is untransformed once settled; closing it
	/// leaves a fading ghost that expires. With motion off, nothing is transformed or kept.
	#[test]
	fn layers_animate_in_ghost_out_and_respect_reduced_motion() {
		for animation_time in [0.15, 0.0] {
			let ctx = egui::Context::default();
			ctx.global_style_mut(|style| style.animation_time = animation_time);
			install(&ctx);
			let mut time = 0.0;
			let mut frame = |open: bool, step: f64| {
				time += step;
				let input = egui::RawInput {
					time: Some(time),
					..Default::default()
				};
				let output = ctx.run_ui(input, |ui| {
					if open {
						egui::Area::new(Id::unique("popup"))
							.order(Order::Foreground)
							.fixed_pos(egui::pos2(100.0, 100.0))
							.show(ui.ctx(), |ui| {
								ui.painter().rect_filled(
									Rect::from_min_size(
										egui::pos2(100.0, 100.0),
										egui::vec2(80.0, 40.0),
									),
									0,
									egui::Color32::RED,
								);
							});
					}
				});
				let shapes = output.shapes.clone();
				output.drop_without_applying_deltas();
				shapes
			};
			let red = |shapes: &[egui::epaint::ClippedShape]| -> Vec<(TSTransform, egui::Color32)> {
				shapes
					.iter()
					.filter_map(|clipped| match &clipped.shape {
						egui::Shape::Rect(rect) if rect.fill.r() > 0 && rect.fill.g() == 0 => {
							Some((clipped.transform_after_tessellation, rect.fill))
						}
						_ => None,
					})
					.collect()
			};
			let _ = frame(false, 0.0);
			let _ = frame(true, 1.0 / 60.0);
			let opening = red(&frame(true, 1.0 / 60.0));
			assert_eq!(opening.len(), 1);
			assert_eq!(opening[0].0 != TSTransform::IDENTITY, animation_time > 0.0);
			let settled = red(&frame(true, 1.0));
			assert_eq!(settled[0].0, TSTransform::IDENTITY);
			let closed = red(&frame(false, 1.0 / 60.0));
			let fading = red(&frame(false, 1.0 / 60.0));
			if animation_time > 0.0 {
				// Continuous with the last open frame, then fading.
				assert_eq!(closed.len(), 1, "closed layer leaves a ghost");
				assert_eq!(fading.len(), 1);
				assert!(fading[0].1.a() < closed[0].1.a(), "ghost fades");
			} else {
				assert!(closed.is_empty() && fading.is_empty());
			}
			assert!(red(&frame(false, 1.0)).is_empty(), "ghost expires");
		}
	}

	#[test]
	fn springs_settle_on_target_and_advance_once_per_frame() {
		let ctx = egui::Context::default();
		let id = Id::unique("spring");
		let mut value = 0.0;
		for frame in 0..120 {
			let input = egui::RawInput {
				time: Some(f64::from(frame) / 60.0),
				..Default::default()
			};
			ctx.run_ui(input, |ui| {
				value = spring(
					ui.ctx(),
					Fx::Hover,
					id,
					if frame == 0 { 0.0 } else { 100.0 },
					0.3,
				);
				// A second read in the same pass must not step the spring again.
				assert_eq!(spring(ui.ctx(), Fx::Hover, id, 100.0, 0.3), value);
			})
			.drop_without_applying_deltas();
		}
		assert_eq!(value, 100.0);
	}

	#[test]
	fn fx_gating_and_speed_scaling() {
		let ctx = egui::Context::default();
		ctx.global_style_mut(|style| style.animation_time = 0.15);
		assert!(on(&ctx, Fx::Reactions));
		assert_eq!(speed(&ctx), 1.0);
		assert!((duration(&ctx, Fx::Reactions, 0.4) - 0.4).abs() < 1e-5);

		publish(
			&ctx,
			true,
			Settings {
				reactions: false,
				calls: false,
				speed_percent: 200,
				..Default::default()
			},
		);
		assert!(!on(&ctx, Fx::Reactions));
		assert!(!on(&ctx, Fx::Calls));
		assert!(on(&ctx, Fx::Popups));
		assert_eq!(duration(&ctx, Fx::Reactions, 0.4), 0.0);
		assert_eq!(duration(&ctx, Fx::Calls, 0.4), 0.0);
		assert!((duration(&ctx, Fx::Popups, 0.4) - 0.2).abs() < 1e-5);

		// Master plugin switch off disables every category.
		publish(&ctx, false, Settings::default());
		assert!(!on(&ctx, Fx::Popups));
		assert_eq!(scaled_time(&ctx, Fx::Popups, 2.0), 0.0);

		// Speed clamps cleanly to 0.5x..=2.0x.
		assert_eq!(
			Settings {
				speed_percent: 10,
				..Default::default()
			}
			.speed(),
			0.5
		);
		assert_eq!(
			Settings {
				speed_percent: 400,
				..Default::default()
			}
			.speed(),
			2.0
		);

		// Reduced motion overrides enabled plugin.
		publish(&ctx, true, Settings::default());
		ctx.global_style_mut(|style| style.animation_time = 0.0);
		assert!(!on(&ctx, Fx::Reactions));
		assert!(!on(&ctx, Fx::Hover));
	}

	#[test]
	fn fly_arc_math_overshoot_scale_tilt_and_edge_fade() {
		let from = Rect::from_center_size(egui::pos2(300.0, 420.0), egui::Vec2::splat(32.0));
		let to = Rect::from_center_size(egui::pos2(120.0, 260.0), egui::Vec2::splat(18.0));

		let start = eval_fly_arc(from, to, 0.0, 1.35, 0.24, false);
		assert!((start.center - from.center()).length() < 1e-3);
		assert!((start.size - from.size()).length() < 1e-3);
		assert!(start.angle.abs() < 1e-5);
		assert_eq!(start.alpha, 1.0);

		let mid = eval_fly_arc(from, to, 0.5, 1.35, 0.24, false);
		let chord_mid = from.center().lerp(to.center(), 0.5);
		assert!(mid.center.y < chord_mid.y, "flight should arc upward");
		let linear_mid_size = (from.width() + to.width()) * 0.5;
		assert!(
			mid.size.x > linear_mid_size * 1.25,
			"mid-flight should scale up (~1.35x): got {} vs linear {}",
			mid.size.x,
			linear_mid_size
		);
		assert!(mid.angle.abs() > 0.05, "mid-flight should tilt subtly");
		assert_eq!(mid.alpha, 1.0);

		let end = eval_fly_arc(from, to, 1.0, 1.35, 0.24, false);
		assert!((end.center - to.center()).length() < 1e-3);
		assert!((end.size - to.size()).length() < 1e-3);
		assert!(end.angle.abs() < 1e-5);
		assert_eq!(end.alpha, 1.0);

		assert!(
			ease_out_back(0.7, 0.78) > 1.0,
			"ease_out_back overshoots slightly"
		);
		assert!((ease_out_back(1.0, 0.78) - 1.0).abs() < 1e-5);

		// Off-screen fade-out reaches alpha 0 cleanly.
		let faded = eval_fly_arc(from, to, 1.0, 1.35, 0.24, true);
		assert!(faded.alpha < 1e-4);

		// Viewport edge clamping.
		let viewport = Rect::from_min_max(egui::pos2(50.0, 60.0), egui::pos2(500.0, 460.0));
		assert_eq!(
			nearest_edge_point(viewport, egui::pos2(200.0, 10.0)),
			egui::pos2(200.0, 60.0)
		);
		assert_eq!(
			nearest_edge_point(viewport, egui::pos2(200.0, 75.0)),
			egui::pos2(200.0, 60.0)
		);
		assert_eq!(
			nearest_edge_point(viewport, egui::pos2(200.0, 445.0)),
			egui::pos2(200.0, 460.0)
		);
	}

	#[test]
	fn pop_peak_springs_to_target_crest_and_settles() {
		let ctx = egui::Context::default();
		ctx.global_style_mut(|style| style.animation_time = 0.15);
		let id = Id::unique("pop-peak-test");
		let mut peak_seen = 1.0_f32;
		let mut final_scale = 1.0_f32;
		for frame in 0..90 {
			let input = egui::RawInput {
				time: Some(f64::from(frame) / 60.0),
				..Default::default()
			};
			ctx.run_ui(input, |ui| {
				let key = if frame == 0 { 0 } else { 1 };
				let scale = pop_peak(ui.ctx(), Fx::Reactions, id, key, 1.24);
				peak_seen = peak_seen.max(scale);
				final_scale = scale;
			})
			.drop_without_applying_deltas();
		}
		assert!(
			(1.20..=1.28).contains(&peak_seen),
			"expected spring crest near 1.24, got {peak_seen}"
		);
		assert!(
			(final_scale - 1.0).abs() < 0.01,
			"expected spring to settle at 1.0, got {final_scale}"
		);
	}

	#[test]
	fn roll_held_defers_until_impact_then_rolls_and_settles() {
		let ctx = egui::Context::default();
		ctx.global_style_mut(|style| style.animation_time = 0.15);
		let id = Id::unique("roll-held-test");
		let run = |time: f64, value: u64, hold: bool| {
			let mut result = (0, None);
			ctx.run_ui(
				egui::RawInput {
					time: Some(time),
					..Default::default()
				},
				|ui| {
					result = roll_held(ui.ctx(), Fx::Reactions, id, value, hold);
				},
			)
			.drop_without_applying_deltas();
			result
		};
		assert_eq!(run(0.0, 2, false), (2, None));
		// While held in flight, keeps displaying 2 with no roll.
		assert_eq!(run(0.1, 3, true), (2, None));
		// On impact (`hold = false`), begins rolling from 2 -> 3.
		let (shown, rolling) = run(0.2, 3, false);
		assert_eq!(shown, 3);
		assert!(matches!(rolling, Some((2, t)) if t < 0.1));
		// Mid-roll advances smoothly.
		let (_, mid) = run(0.35, 3, false);
		assert!(matches!(mid, Some((2, t)) if t > 0.5 && t < 1.0));
		// Settled after duration.
		assert_eq!(run(1.0, 3, false), (3, None));

		// With Reactions disabled, snaps immediately.
		publish(
			&ctx,
			true,
			Settings {
				reactions: false,
				..Default::default()
			},
		);
		assert_eq!(run(1.1, 4, false), (4, None));
	}

	#[test]
	fn foreground_fly_tracks_target_triggers_impact_burst_and_zero_idle_cpu() {
		let ctx = egui::Context::default();
		ctx.global_style_mut(|style| style.animation_time = 0.15);
		install(&ctx);
		let target = Id::unique("reaction-target");
		let viewport_id = Id::unique("reaction-viewport");
		let target_rect = Rect::from_center_size(egui::pos2(140.0, 200.0), egui::Vec2::splat(18.0));
		let from_rect = Rect::from_center_size(egui::pos2(340.0, 380.0), egui::Vec2::splat(32.0));
		let viewport = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(600.0, 500.0));

		// Idle before anything is spawned.
		assert!(!has_active_overlay(&ctx));
		assert_eq!(impact_count(&ctx, target), 0);

		let step = |time: f64, show_target: bool, spawn: bool| {
			let output = ctx.run_ui(
				egui::RawInput {
					time: Some(time),
					screen_rect: Some(viewport),
					..Default::default()
				},
				|ui| {
					report_viewport(ui.ctx(), Fx::Reactions, viewport_id, viewport);
					if show_target {
						report_target(ui.ctx(), Fx::Reactions, target, target_rect);
					}
					if spawn {
						spawn_fly(
							ui.ctx(),
							FlySpec {
								fx: Fx::Reactions,
								target,
								fallback_target: None,
								viewport: Some(viewport_id),
								from: from_rect,
								default_to: target_rect,
								sprite: FlySprite::Text {
									text: "🔥".into(),
									color: egui::Color32::WHITE,
								},
								burst_color: egui::Color32::from_rgb(26, 114, 232),
								duration: 0.30,
								peak_scale: 1.35,
								max_tilt: 0.24,
								burst_on_impact: true,
							},
						);
					}
				},
			);
			let shapes_count = output.shapes.len();
			output.drop_without_applying_deltas();
			shapes_count
		};

		// Frame 0: spawn flight while target is visible.
		let shapes_mid = step(0.0, true, true);
		assert!(
			shapes_mid > 0,
			"flying sprite should paint foreground shapes"
		);
		assert!(is_fly_in_flight(&ctx, target));
		assert!(has_active_overlay(&ctx));
		assert_eq!(impact_count(&ctx, target), 0);

		// Frame mid-flight.
		let _ = step(0.15, true, false);
		assert!(is_fly_in_flight(&ctx, target));
		assert_eq!(impact_count(&ctx, target), 0);

		// Impact frame (`t >= 1.0`): flight finishes, impact count bumps, radial burst spawns.
		let _ = step(0.35, true, false);
		assert!(!is_fly_in_flight(&ctx, target));
		assert_eq!(impact_count(&ctx, target), 1);
		assert!(has_active_overlay(&ctx), "impact burst should be active");

		// After burst completes: zero active overlays (0% idle CPU).
		let _ = step(1.0, true, false);
		assert!(!has_active_overlay(&ctx));

		// Off-screen target fades toward edge without incrementing impact_count.
		let _ = step(2.0, false, true);
		let _ = step(2.4, false, false);
		assert_eq!(impact_count(&ctx, target), 1);
		assert!(!has_active_overlay(&ctx));

		// Disabled category spawns nothing at all.
		publish(
			&ctx,
			true,
			Settings {
				reactions: false,
				..Default::default()
			},
		);
		let _ = step(3.0, true, true);
		assert!(!has_active_overlay(&ctx));
	}
}
