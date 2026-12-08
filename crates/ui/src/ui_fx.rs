//! Shared micro-animation helpers for the built-in Animations plugin.
//!
//! Everything here goes through [`crate::motion`]: the plugin's master switch, each
//! [`Fx`] category, the playback speed and OS Reduce Motion all decide whether a helper
//! animates, snaps immediately, or does nothing at all.
//!
//! Every helper is paint-only and converges to an exact final value. It asks for another
//! frame only while it is still moving, so once a popup has popped in or a pill has settled
//! the window goes back to sleep with zero idle CPU. Values settle on a strict threshold
//! rather than approaching the target forever.

use crate::motion::{self, Fx};
use egui::{Color32, Context, Id, Pos2, Rect, Vec2, layers::ShapeIdx};

/// A spring is settled once it is this close to its target (relative to its size)…
const SETTLE_VALUE: f32 = 0.002;
/// …and moving slower than this (also relative), so it snaps home instead of creeping.
const SETTLE_VELOCITY: f32 = 0.02;
/// Response (period in seconds) of the pop-in spring: crisp, with a soft landing.
const POP_RESPONSE: f32 = 0.21;
/// A spring untouched for longer than this snaps, so an item scrolled out of view does not
/// fly in from where it was last seen when it returns.
const SNAP_AFTER: f64 = 0.25;

/// A single damped spring, stepped by wall-clock time.
#[derive(Clone, Copy)]
struct SpringState {
	value: f32,
	velocity: f32,
	time: f64,
	/// Last frame this spring was read; pop-ins restart after a gap, like a reopened popup.
	frame: u64,
}

/// Integrates the spring toward `target` with fixed sub-steps (stable at any frame rate) and
/// reports whether it is still moving. A second read in the same pass sees zero elapsed time
/// and cannot step twice.
fn advance(
	state: &mut SpringState,
	now: f64,
	target: f32,
	response: f32,
	damping: f32,
	rate: f32,
) -> bool {
	let elapsed = (now - state.time) as f32;
	state.time = now;
	if elapsed.is_finite() && elapsed > 0.0 {
		let omega = std::f32::consts::TAU / (response / rate.max(0.1)).max(0.05);
		let (stiffness, drag) = (omega * omega, 2.0 * damping * omega);
		let steps = (elapsed * 240.0).ceil().max(1.0) as u32;
		let step = elapsed / steps as f32;
		let (mut value, mut velocity) = (state.value, state.velocity);
		for _ in 0..steps {
			velocity += (stiffness * (target - value) - drag * velocity) * step;
			value += velocity * step;
		}
		state.value = value;
		state.velocity = velocity;
	}
	let scale = 1.0 + target.abs();
	if (target - state.value).abs() <= SETTLE_VALUE * scale
		&& state.velocity.abs() <= SETTLE_VELOCITY * scale
	{
		state.value = target;
		state.velocity = 0.0;
		false
	} else {
		true
	}
}

/// Springs `target` under `id` and settles exactly on it. Reads at rest (the first sight, or
/// after a long pause) start on target; with animations off it returns `target` at once and
/// keeps no state.
pub fn spring(ctx: &Context, fx: Fx, id: Id, target: f32, response: f32) -> f32 {
	let now = ctx.input(|input| input.time);
	let frame = ctx.cumulative_frame_nr();
	let mut state = ctx
		.data_mut(|data| data.get_temp::<SpringState>(id))
		.unwrap_or(SpringState {
			value: target,
			velocity: 0.0,
			time: now,
			frame,
		});
	if !motion::on(ctx, fx) || now < state.time || now - state.time > SNAP_AFTER {
		state.value = target;
		state.velocity = 0.0;
		state.time = now;
		state.frame = frame;
		ctx.data_mut(|data| data.insert_temp(id, state));
		return target;
	}
	let moving = advance(&mut state, now, target, response, 0.84, motion::speed(ctx));
	ctx.data_mut(|data| data.insert_temp(id, state));
	if moving {
		ctx.request_repaint();
	}
	state.value
}

/// A paint-only pop-in, ready to hand to [`paint_pop`].
#[derive(Clone, Copy, Debug)]
pub struct PopIn {
	/// Scale about the popup's centre, from the first scale up to `1.0`.
	pub scale: f32,
	/// Opacity, `0.0` at the start and exactly `1.0` once settled.
	pub opacity: f32,
	/// Upward float still to apply, in points (positive means up).
	pub rise: f32,
	/// Whether this call asked for another frame.
	pub animating: bool,
}

impl PopIn {
	/// Fully settled: draw normally, no transform, no extra frames.
	pub const SETTLED: Self = Self {
		scale: 1.0,
		opacity: 1.0,
		rise: 0.0,
		animating: false,
	};

	pub fn is_settled(self) -> bool {
		!self.animating
	}
}

/// Popping in progress for something that is shown every frame it exists under `id`.
///
/// It starts at `first_scale` and zero opacity, rises `rise` points and ends at rest. It
/// animates again when the caller stops showing it for a frame (a closed and reopened popup)
/// or when motion is switched off, in which case it is already settled.
pub fn pop_in(ctx: &Context, fx: Fx, id: Id, first_scale: f32, rise: f32) -> PopIn {
	if !motion::on(ctx, fx) {
		ctx.data_mut(|data| data.remove::<SpringState>(id));
		return PopIn::SETTLED;
	}
	let now = ctx.input(|input| input.time);
	let frame = ctx.cumulative_frame_nr();
	let mut state = ctx
		.data_mut(|data| data.get_temp::<SpringState>(id))
		.unwrap_or(SpringState {
			value: 0.0,
			velocity: 0.0,
			time: now,
			frame,
		});
	// A gap of a frame means it was not shown last frame: start the pop again.
	if state.frame + 1 < frame || now < state.time {
		state.value = 0.0;
		state.velocity = 0.0;
		state.time = now;
	}
	state.frame = frame;
	let moving = advance(&mut state, now, 1.0, POP_RESPONSE, 0.86, motion::speed(ctx));
	ctx.data_mut(|data| data.insert_temp(id, state));
	if moving {
		ctx.request_repaint();
	}
	let progress = state.value.clamp(0.0, 1.0);
	PopIn {
		scale: egui::lerp(first_scale..=1.0, progress),
		opacity: progress,
		rise: rise * (1.0 - progress),
		animating: moving,
	}
}

/// Scales and lifts everything painted since `mark` about `anchor` for a pop-in.
///
/// Paint-only: layout and hit areas stay at their final positions, as [`motion`] requires.
pub fn paint_pop(ui: &egui::Ui, mark: ShapeIdx, anchor: Pos2, pop: PopIn) {
	motion::suppress_layer_entrance(ui.ctx(), ui.layer_id());
	if pop.is_settled() {
		return;
	}
	motion::scale_since(ui, mark, anchor, pop.scale);
	if pop.rise != 0.0 {
		motion::slide(ui, mark, Vec2::new(0.0, -pop.rise));
	}
}

/// Fades a modal scrim from transparent to `base` while `id` stays open.
///
/// egui's modal backdrop is painted by the modal itself, so the animated colour is passed
/// to it each frame; with animations off the full colour is returned immediately.
pub fn scrim(ctx: &Context, fx: Fx, id: Id, base: Color32) -> Color32 {
	if !motion::on(ctx, fx) {
		return base;
	}
	let t = motion::appear(ctx, fx, id, 1.3);
	if t >= 1.0 {
		base
	} else {
		base.gamma_multiply(t)
	}
}

/// Fraction of a timed notice still to run, clamped to `0..=1`.
pub fn countdown(remaining: f64, lifetime: f64) -> f32 {
	if lifetime <= 0.0 {
		0.0
	} else {
		(remaining / lifetime).clamp(0.0, 1.0) as f32
	}
}

/// Paints a progress strip of `fraction` of `rect`'s width along its bottom edge.
///
/// The caller decides how often to repaint; a notice resting on screen only needs enough
/// frames to keep its countdown moving, not a full refresh rate.
pub fn progress_strip(painter: &egui::Painter, rect: Rect, fraction: f32, fill: Color32) {
	let fraction = fraction.clamp(0.0, 1.0);
	if fraction <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
		return;
	}
	let width = (rect.width() * fraction).max(rect.height());
	painter.rect_filled(
		Rect::from_min_size(rect.min, Vec2::new(width, rect.height())),
		(rect.height() / 2.0).round().max(1.0) as u8,
		fill,
	);
}

/// A card's place in a collapsed notification stack, measured from the front card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackPose {
	/// Downward offset in points.
	pub offset: f32,
	/// Scale about the card's centre.
	pub scale: f32,
}

/// Stack pose for a card `depth` layers behind the front one.
///
/// Depth is continuous so a spring can drive it: `0` is the front card at rest, and every
/// whole layer behind it sits `overlap` points lower and `shrink` smaller. Depth is capped
/// at three visible layers, so a long stack never grows past a few points.
pub fn stack_pose(depth: f32, overlap: f32, shrink: f32) -> StackPose {
	let layers = depth.clamp(0.0, 3.0);
	StackPose {
		offset: overlap * layers,
		scale: 1.0 - shrink.max(0.0) * layers,
	}
}

/// Progress and opacity of a card being swiped sideways to dismiss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwipePose {
	/// Dismissal progress in `0.0..=1.0`.
	pub progress: f32,
	/// Opacity multiplier in `0.0..=1.0`.
	pub opacity: f32,
}

/// Swipe pose for a horizontal drag of `dx` points across a card `width` wide.
///
/// Progress eases out so the last few points of travel do most of the fading, and the sign
/// of the drag does not matter: a swipe either way dismisses.
pub fn swipe_pose(dx: f32, width: f32) -> SwipePose {
	let travel = (dx.abs() / width.max(1.0)).clamp(0.0, 1.0);
	let progress = travel * (2.0 - travel);
	SwipePose {
		progress,
		opacity: 1.0 - progress * progress,
	}
}

/// Intersects the clip rect of the shapes painted in `from..to` with `clip`, so a region can
/// reveal through a shrinking or growing window without moving its layout.
pub fn clip_range(ui: &egui::Ui, from: ShapeIdx, to: ShapeIdx, clip: Rect) {
	if to.0 <= from.0 {
		return;
	}
	ui.ctx().graphics_mut(|graphics| {
		let list = graphics.entry(ui.layer_id());
		let end = list.next_idx().0.min(to.0);
		for index in from.0..end {
			list.mutate_shape(ShapeIdx(index), |clipped| {
				clipped.clip_rect = clipped.clip_rect.intersect(clip);
			});
		}
	});
}

/// One dot of a typing wave: how far it lifts, how visible it is, and its size multiplier.
#[derive(Clone, Copy, Debug)]
pub struct Wave {
	/// Upward lift in points (positive means up).
	pub lift: f32,
	/// Opacity multiplier in `0.4..=1.0`.
	pub opacity: f32,
	/// Radius multiplier in `0.9..=1.06`.
	pub scale: f32,
}

impl Wave {
	/// A dot at rest, for reduced motion or an unfocused window.
	pub const STILL: Self = Self {
		lift: 0.0,
		opacity: 0.62,
		scale: 0.92,
	};
}

/// Sinusoidal pose for dot `index` at `time` seconds. Successive dots lag by `lag` of a
/// period, which turns three pulses into a travelling wave. `lift` is the peak lift.
pub fn wave(time: f64, index: usize, period: f64, lag: f64, lift: f32) -> Wave {
	let phase = (time / period.max(0.001) - index as f64 * lag).rem_euclid(1.0);
	let pulse = (0.5 - 0.5 * (phase * std::f64::consts::TAU).cos()) as f32;
	Wave {
		lift: lift * pulse,
		opacity: 0.4 + 0.6 * pulse,
		scale: 0.9 + 0.16 * pulse,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use egui::{RawInput, ViewportId};
	use std::time::Duration;

	fn repaint_delay(output: &egui::FullOutput) -> Duration {
		output.viewport_output[&ViewportId::ROOT].repaint_delay
	}

	/// A spring reaches its target exactly and then stops asking for frames, so a settled
	/// animation costs nothing.
	#[test]
	fn spring_settles_exactly_and_then_asks_for_no_frames() {
		let ctx = Context::default();
		let id = Id::unique("ui-fx-spring");
		let mut value = f32::NAN;
		let mut time = 0.0;
		for _ in 0..180 {
			time += 1.0 / 60.0;
			ctx.run_ui(
				RawInput {
					time: Some(time),
					..Default::default()
				},
				|ui| value = spring(ui.ctx(), Fx::Hover, id, 1.0, 0.3),
			)
			.drop_without_applying_deltas();
		}
		assert_eq!(value, 1.0, "the spring must land on its target exactly");
		let output = ctx.run_ui(
			RawInput {
				time: Some(time),
				..Default::default()
			},
			|ui| value = spring(ui.ctx(), Fx::Hover, id, 1.0, 0.3),
		);
		assert_eq!(value, 1.0);
		assert_eq!(
			repaint_delay(&output),
			Duration::MAX,
			"a settled spring must not schedule another frame"
		);
		output.drop_without_applying_deltas();
	}

	/// Reduce Motion (and the plugin being switched off) snaps every helper to its final
	/// value and asks for no frames.
	#[test]
	fn reduced_motion_snaps_and_sleeps() {
		let ctx = Context::default();
		ctx.global_style_mut(|style| style.animation_time = 0.0);
		let mut time = 0.0;
		let mut pop = PopIn::SETTLED;
		let mut value = 0.0;
		let mut frame = |time: f64| {
			ctx.run_ui(
				RawInput {
					time: Some(time),
					..Default::default()
				},
				|ui| {
					pop = pop_in(
						ui.ctx(),
						Fx::Popups,
						Id::unique("ui-fx-pop-reduced"),
						0.95,
						6.0,
					);
					value = spring(
						ui.ctx(),
						Fx::Hover,
						Id::unique("ui-fx-spring-reduced"),
						7.5,
						0.3,
					);
				},
			)
		};
		// The first passes settle the context itself (font atlas) and each asks for the next;
		// once those have drained, reduced motion must stop scheduling frames.
		for _ in 0..3 {
			time += 1.0 / 60.0;
			frame(time).drop_without_applying_deltas();
		}
		for _ in 0..2 {
			time += 1.0 / 60.0;
			let output = frame(time);
			assert_eq!(
				repaint_delay(&output),
				Duration::MAX,
				"reduced motion must not schedule frames"
			);
			output.drop_without_applying_deltas();
		}
		assert!(!pop.animating);
		assert_eq!((pop.scale, pop.opacity, pop.rise), (1.0, 1.0, 0.0));
		assert_eq!(value, 7.5);
	}

	/// A pop-in starts small and transparent, settles at rest, and replays after the caller
	/// stops showing it for a frame (a popup that closed and reopened).
	#[test]
	fn pop_in_converges_then_replays_after_a_gap() {
		let ctx = Context::default();
		let id = Id::unique("ui-fx-pop-replay");
		let mut time = 0.0;
		let sample = |time: f64, show: bool| {
			let mut pop = None;
			ctx.run_ui(
				RawInput {
					time: Some(time),
					..Default::default()
				},
				|ui| {
					if show {
						pop = Some(pop_in(ui.ctx(), Fx::Popups, id, 0.95, 6.0));
					}
				},
			)
			.drop_without_applying_deltas();
			pop
		};
		let first = sample(time, true).expect("shown on the first frame");
		assert!(first.opacity < 0.5 && first.scale < 1.0);
		for _ in 0..120 {
			time += 1.0 / 60.0;
			sample(time, true);
		}
		time += 1.0 / 60.0;
		let settled = sample(time, true).expect("still shown");
		assert_eq!(
			(settled.scale, settled.opacity, settled.rise),
			(1.0, 1.0, 0.0)
		);
		assert!(!settled.animating);
		// A missing frame means it closed, so the next showing pops in again.
		time += 1.0 / 60.0;
		assert!(sample(time, false).is_none());
		time += 1.0 / 60.0;
		let reopened = sample(time, true).expect("reopened");
		assert!(reopened.opacity < 0.5);
	}

	/// The typing wave stays in its documented range, lags each dot, and repeats every period.
	#[test]
	fn typing_wave_bounces_within_bounds_and_lags_each_dot() {
		let (period, lag, lift) = (1.2, 0.18, 2.2);
		let first = wave(0.3, 0, period, lag, lift);
		let second = wave(0.3, 1, period, lag, lift);
		assert!((0.0..=lift).contains(&first.lift));
		assert!((0.4..=1.0).contains(&first.opacity));
		assert!((0.9..=1.06).contains(&first.scale));
		assert_ne!(first.lift, second.lift, "dots must travel as a wave");
		let later = wave(0.3 + period, 0, period, lag, lift);
		assert!((later.lift - first.lift).abs() < 1e-5);
		assert!((later.opacity - first.opacity).abs() < 1e-5);
		assert_eq!(Wave::STILL.lift, 0.0);
	}

	/// A resting stack tucks each older card lower and smaller, caps the visible depth, and
	/// leaves the front card untouched; a swipe fades out monotonically in either direction.
	#[test]
	fn toast_stack_and_swipe_math_stays_bounded() {
		let front = stack_pose(0.0, 12.0, 0.04);
		assert_eq!((front.offset, front.scale), (0.0, 1.0));
		let second = stack_pose(1.0, 12.0, 0.04);
		let third = stack_pose(2.0, 12.0, 0.04);
		assert!(second.offset > front.offset && second.scale < front.scale);
		assert!(third.offset > second.offset && third.scale < second.scale);
		let deep = stack_pose(9.0, 12.0, 0.04);
		assert!(
			(deep.offset - 36.0).abs() < 1e-4,
			"depth caps at three cards"
		);
		assert!((deep.scale - 0.88).abs() < 1e-4);
		assert_eq!(
			stack_pose(-4.0, 12.0, 0.04),
			front,
			"depth never goes below zero"
		);

		let rest = swipe_pose(0.0, 320.0);
		assert_eq!((rest.progress, rest.opacity), (0.0, 1.0));
		let half = swipe_pose(160.0, 320.0);
		assert!(half.progress > 0.0 && half.progress < 1.0);
		assert!(half.opacity < 1.0 && half.opacity > 0.0);
		let full = swipe_pose(-320.0, 320.0);
		assert_eq!((full.progress, full.opacity), (1.0, 0.0));
		assert!(
			(swipe_pose(-90.0, 320.0).progress - swipe_pose(90.0, 320.0).progress).abs() < 1e-6
		);
		assert_eq!(
			swipe_pose(50.0, 0.0).progress,
			1.0,
			"a zero width still dismisses"
		);
	}
}
