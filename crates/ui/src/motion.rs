//! Paint-only motion. Layout, keyboard focus and hit areas stay at their final positions.
//!
//! Everything here follows `style.animation_time`: zero (Reduce Motion, `MELON_REDUCE_MOTION`)
//! snaps every value to its target.

use std::collections::{HashMap, HashSet};

use egui::{Context, Id, LayerId, Order, Rect, Response, Ui, emath::TSTransform};

/// Applying the curve to the live progress keeps both directions continuous when retargeted.
pub(crate) fn state(ui: &Ui, id: Id, active: bool, pace: f32) -> f32 {
	let t = ui
		.ctx()
		.animate_bool_with_time(id, active, ui.style().animation_time * pace);
	t * t * (3.0 - 2.0 * t)
}

/// Hover highlight: lights at once under the pointer and trails off once it leaves, so a
/// sweep across a list leaves a short, soft wake.
pub(crate) fn hover(ui: &Ui, id: Id, on: bool, pace: f32) -> f32 {
	let time = if on {
		0.0
	} else {
		ui.style().animation_time * pace
	};
	let t = ui.ctx().animate_bool_with_time(id, on, time);
	t * t * (3.0 - 2.0 * t)
}

/// A pointer press gets paint feedback on the first frame, then releases with easing.
pub(crate) fn press(ui: &Ui, response: &Response) -> f32 {
	let down = ui.is_enabled() && response.is_pointer_button_down_on();
	let pressure = ui.ctx().animate_bool_with_time(
		response.id.with("pressure"),
		down,
		ui.style().animation_time * if down { 0.35 } else { 0.8 },
	);
	if down { pressure.max(0.45) } else { pressure }
}

/// Fade between destination IDs in a single view, without retaining state per destination.
/// Returns the eased progress so callers can add movement on top.
pub(crate) fn destination(
	ui: &mut Ui,
	slot: Id,
	destination: Id,
	duration_scale: f32,
	floor: f32,
) -> f32 {
	let t = arrival(ui.ctx(), slot, destination, duration_scale);
	if t < 1.0 {
		ui.multiply_opacity(egui::lerp(floor..=1.0, t));
	}
	t
}

/// Where a region's paint starts, for [`slide`].
pub(crate) fn paint_mark(ui: &Ui) -> egui::layers::ShapeIdx {
	ui.ctx().graphics(|graphics| {
		graphics
			.get(ui.layer_id())
			.map_or(egui::layers::ShapeIdx(0), |list| list.next_idx())
	})
}

/// Offsets everything painted since `mark`, after pixel snapping so it lands without a jump.
pub(crate) fn slide(ui: &Ui, mark: egui::layers::ShapeIdx, offset: egui::Vec2) {
	if offset.length_sq() > 0.0 {
		ui.ctx().graphics_mut(|graphics| {
			let list = graphics.entry(ui.layer_id());
			let end = list.next_idx();
			list.transform_after_rounding_range(mark, end, TSTransform::from_translation(offset));
		});
	}
}

/// Eased 0..1 progress since `key` last changed under `slot`; 1.0 once settled.
pub(crate) fn arrival(ctx: &Context, slot: Id, key: Id, duration_scale: f32) -> f32 {
	let now = ctx.input(|input| input.time);
	let duration = f64::from(ctx.global_style().animation_time * duration_scale);
	let start = ctx.data_mut(|data| {
		let state = data.get_temp_mut_or(slot, (key, f64::NEG_INFINITY));
		if state.0 != key {
			*state = (key, now);
		}
		state.1
	});
	if duration <= 0.0 || now - start >= duration {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - start) / duration) as f32)
}

/// Eased 0..1 progress since `slot` was first seen; 1.0 once settled. Unlike [`arrival`],
/// the first sight is the start, for things that only exist once they arrive.
pub(crate) fn since_seen(ctx: &Context, slot: Id, duration_scale: f32) -> f32 {
	let now = ctx.input(|input| input.time);
	let start = ctx.data_mut(|data| *data.get_temp_mut_or(slot, now));
	let duration = f64::from(ctx.global_style().animation_time * duration_scale);
	if duration <= 0.0 || now - start >= duration {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - start) / duration) as f32)
}

/// Eased 0..1 progress since `id` started being shown: call it every frame the thing is
/// visible; a frame without a call means it left, so the next showing animates again.
pub(crate) fn appear(ctx: &Context, id: Id, duration_scale: f32) -> f32 {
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
	let duration = f64::from(ctx.global_style().animation_time * duration_scale);
	if duration <= 0.0 || now - start >= duration {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - start) / duration) as f32)
}

/// Fast, confident deceleration (the `cubic-bezier(0.16, 1, 0.3, 1)` family).
pub(crate) fn expo_out(t: f32) -> f32 {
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
	if ctx.global_style().animation_time <= 0.0 || elapsed > 0.25 {
		state = fresh;
	} else if elapsed > 0.0 {
		// Fixed sub-steps keep stiff springs stable at any frame rate; later passes of the
		// same frame see zero elapsed time and do not advance twice.
		let steps = (elapsed * 240.0).ceil().max(1.0);
		let h = elapsed / steps;
		let mut moving = false;
		for i in 0..N {
			let omega = std::f32::consts::TAU / response[i].max(0.05);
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

/// A single spring with a little overshoot, for values that should feel physical.
pub(crate) fn spring(ctx: &Context, id: Id, target: f32, response: f32) -> f32 {
	springs(ctx, id, [target], [response], 0.72)[0]
}

/// Restarts spring `id` from `value` at rest, so its next read springs back to the target.
fn kick(ctx: &Context, id: Id, value: f32) {
	if ctx.global_style().animation_time <= 0.0 {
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
pub(crate) fn pop(ctx: &Context, id: Id, key: u64, first: Option<f32>, bump: f32) -> f32 {
	let spring_id = id.with("pop");
	match changed(ctx, id.with("pop-key"), key) {
		None => {
			if let Some(first) = first {
				kick(ctx, spring_id, first);
			}
		}
		Some(true) => kick(ctx, spring_id, bump),
		Some(false) => {}
	}
	springs(ctx, spring_id, [1.0], [0.34], 0.5)[0]
}

/// Scales everything painted since `mark` about `center`, after pixel snapping.
pub(crate) fn scale_since(ui: &Ui, mark: egui::layers::ShapeIdx, center: egui::Pos2, scale: f32) {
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
pub(crate) fn roll(ctx: &Context, id: Id, value: u64) -> Option<(u64, f32)> {
	let now = ctx.input(|input| input.time);
	let key = id.with("roll");
	let (previous, start) = ctx.data_mut(|data| {
		let (shown, previous, start) =
			data.get_temp::<(u64, u64, f64)>(key)
				.unwrap_or((value, value, f64::NEG_INFINITY));
		let state = if shown == value {
			(shown, previous, start)
		} else {
			(value, shown, now)
		};
		data.insert_temp(key, state);
		(state.1, state.2)
	});
	let duration = f64::from(ctx.global_style().animation_time * 2.4);
	if duration <= 0.0 || now - start >= duration {
		return None;
	}
	ctx.request_repaint();
	Some((previous, expo_out(((now - start) / duration) as f32)))
}

/// Paints a rolling number in `rect`: the old text leaves upward as the new one rises in
/// (downward when the value fell), clipped to the slot so neither spills out.
pub(crate) fn paint_roll(
	painter: &egui::Painter,
	rect: Rect,
	(from, to): (u64, u64),
	t: f32,
	font: egui::FontId,
	color: egui::Color32,
) {
	let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect.expand2(egui::vec2(2.0, 0.0))));
	let travel = rect.height() * 0.85 * if to >= from { 1.0 } else { -1.0 };
	for (text, offset, alpha) in [
		(from, -travel * t, 1.0 - t),
		(to, travel * (1.0 - t), t),
	] {
		let galley = painter.layout_no_wrap(text.to_string(), font.clone(), color);
		let pos = egui::pos2(
			rect.right() - galley.size().x,
			rect.center().y - galley.size().y / 2.0 + offset,
		);
		painter.galley(pos, galley, color.gamma_multiply(alpha));
	}
}

/// A ring of dots that bursts outward from `center` once each time `key` changes.
pub(crate) fn burst(ui: &Ui, id: Id, key: u64, center: egui::Pos2, radius: f32, color: egui::Color32) {
	let ctx = ui.ctx();
	let now = ctx.input(|input| input.time);
	let start_id = id.with("burst-start");
	// Plays when the key changes to a non-zero value: turning on, not off.
	if changed(ctx, id.with("burst-key"), key) == Some(true) && key != 0 {
		ctx.data_mut(|data| data.insert_temp(start_id, now));
	}
	let Some(start) = ctx.data(|data| data.get_temp::<f64>(start_id)) else {
		return;
	};
	let duration = f64::from(ctx.global_style().animation_time * 3.6);
	if duration <= 0.0 || now - start >= duration {
		return;
	}
	ctx.request_repaint();
	let t = ((now - start) / duration) as f32;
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
pub(crate) fn shake(ctx: &Context, id: Id, key: u64) -> f32 {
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
	let duration = 0.42;
	if ctx.global_style().animation_time <= 0.0 || now - start >= duration {
		return 0.0;
	}
	ctx.request_repaint();
	let t = ((now - start) / duration) as f32;
	8.0 * (1.0 - t).powi(2) * (t * std::f32::consts::TAU * 3.5).sin()
}

/// Entrance progress of list item `index` after the list appeared under `key`: each item starts
/// 25 ms after the one before, capped so a long list never waits.
pub(crate) fn stagger(ctx: &Context, slot: Id, key: Id, index: usize) -> f32 {
	let now = ctx.input(|input| input.time);
	let start = ctx.data_mut(|data| {
		let state = data.get_temp_mut_or(slot, (key, now));
		if state.0 != key {
			*state = (key, now);
		}
		state.1
	});
	let duration = f64::from(ctx.global_style().animation_time * 2.0);
	let begin = start + 0.025 * index.min(8) as f64;
	if duration <= 0.0 || now - begin >= duration {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - begin) / duration).max(0.0) as f32)
}

/// Entrance of main-window region `index` (rail, chat, members) the first time it shows in
/// this run: each region follows the one before it in.
pub(crate) fn launch(ctx: &Context, index: usize) -> f32 {
	// Unit tests find widgets by where they are painted.
	if cfg!(test) {
		return 1.0;
	}
	let now = ctx.input(|input| input.time);
	let start = ctx.data_mut(|data| *data.get_temp_mut_or(Id::unique("launch-start"), now));
	let duration = f64::from(ctx.global_style().animation_time * 3.2);
	let begin = start + 0.07 * index as f64;
	if duration <= 0.0 || now - begin >= duration {
		return 1.0;
	}
	ctx.request_repaint();
	expo_out(((now - begin) / duration).max(0.0) as f32)
}

/// Fades and lifts what `add` paints by its region's launch progress.
pub(crate) fn launch_in<R>(ui: &mut Ui, index: usize, add: impl FnOnce(&mut Ui) -> R) -> R {
	let t = launch(ui.ctx(), index);
	if t >= 1.0 {
		return add(ui);
	}
	let (mark, opacity) = (paint_mark(ui), ui.opacity());
	ui.multiply_opacity(egui::lerp(0.05..=1.0, t));
	let result = add(ui);
	ui.set_opacity(opacity);
	slide(ui, mark, egui::vec2(0.0, 14.0 * (1.0 - t)));
	result
}

/// Opens and closes `add` by animating its height. Opening lays the content out in full,
/// clipped to the visible part; the parent advances only that far, so hidden rows take no
/// clicks. Closing replays the last open frame, fading inside the shrinking clip, since the
/// content is often gone by then (a call that ended). Returns `None` while closed or closing.
pub(crate) fn reveal<R>(ui: &mut Ui, id: Id, open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
	let t = state(ui, id.with("reveal"), open, 2.0);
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
		let height = ui.ctx().data(|data| data.get_temp::<f32>(height_id)).unwrap_or(0.0);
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
		let height = ui.ctx().data(|data| data.get_temp::<f32>(height_id)).unwrap_or(0.0);
		let mut child = ui.new_child(
			egui::UiBuilder::new()
				.max_rect(Rect::from_min_size(top, egui::vec2(ui.available_width(), f32::INFINITY)))
				.layout(*ui.layout()),
		);
		child.set_clip_rect(window(height * t));
		child.multiply_opacity(t);
		let inner = add(&mut child);
		let measured = child.min_rect().height();
		ui.allocate_exact_size(egui::vec2(0.0, measured * t), egui::Sense::hover());
		(inner, measured)
	};
	ui.ctx().data_mut(|data| data.insert_temp(height_id, measured));
	// ponytail: clones the region's paint each open frame so a close can replay it; regions
	// over the cap close without the replay.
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
	Some(inner)
}

const MAX_KEPT_SHAPES: usize = 1_500;

#[derive(Clone)]
struct Kept {
	shapes: std::sync::Arc<Vec<egui::epaint::ClippedShape>>,
	top: f32,
}

/// Remembers the rect a click opened something from (a thumbnail), so the layer it opens can
/// grow out of it and shrink back into it.
pub(crate) fn zoom_from(ctx: &Context, rect: Rect) {
	let now = ctx.input(|input| input.time);
	ctx.data_mut(|data| data.insert_temp(Id::unique("zoom-origin"), (rect, now)));
}

/// Where an open layer shows its subject this frame; paired with [`zoom_from`].
pub(crate) fn zoom_to(ctx: &Context, layer: LayerId, rect: Rect) {
	ctx.data_mut(|data| data.insert_temp(Id::unique("zoom-target").with(layer), rect));
}

/// Paints a checkmark drawn on to `progress` (0..=1) of its stroke.
pub(crate) fn paint_check(painter: &egui::Painter, rect: Rect, progress: f32, stroke: egui::Stroke) {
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
pub(crate) fn glide(ctx: &Context, id: Id, target: Rect) -> Rect {
	let previous = ctx.data(|data| data.get_temp::<Spring<4>>(id).map(|s| s.value));
	let (lead, trail) = (0.24, 0.34);
	let response = match previous {
		Some([_, top, _, _]) if target.top() > top + 0.5 => [trail, trail, trail, lead],
		Some([_, top, _, _]) if target.top() < top - 0.5 => [trail, lead, trail, trail],
		_ => [lead; 4],
	};
	let [left, top, right, bottom] = springs(
		ctx,
		id,
		[target.left(), target.top(), target.right(), target.bottom()],
		response,
		0.8,
	);
	Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
}

/// A rect whose edges all spring to `target`, for things that move to a new slot.
pub(crate) fn spring_rect(ctx: &Context, id: Id, target: Rect) -> Rect {
	let [left, top, right, bottom] = springs(
		ctx,
		id,
		[target.left(), target.top(), target.right(), target.bottom()],
		[0.36; 4],
		0.82,
	);
	Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
}

/// Moves everything painted since `mark` for `target` so it shows at `shown` instead.
pub(crate) fn place_since(ui: &Ui, mark: egui::layers::ShapeIdx, target: Rect, shown: Rect) {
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
pub(crate) struct GlideGroup {
	slot: egui::layers::ShapeIdx,
	origin: egui::Pos2,
	id: Id,
}

fn glide_key(ui: &Ui) -> Id {
	Id::unique("glide-group").with(ui.layer_id())
}

impl GlideGroup {
	pub(crate) fn begin(ui: &Ui, id: Id) -> Self {
		let origin = ui.cursor().min;
		ui.ctx()
			.data_mut(|data| data.insert_temp(glide_key(ui), (origin, None::<Rect>)));
		Self {
			slot: ui.painter().add(egui::Shape::Noop),
			origin,
			id,
		}
	}

	pub(crate) fn finish(self, ui: &Ui, radius: u8, fill: egui::Color32) {
		let target = ui.ctx().data_mut(|data| {
			data.remove_temp::<(egui::Pos2, Option<Rect>)>(glide_key(ui))
				.and_then(|(_, rect)| rect)
		});
		if let Some(target) = target {
			let rect = glide(ui.ctx(), self.id, target).translate(self.origin.to_vec2());
			ui.painter()
				.set(self.slot, egui::Shape::rect_filled(rect, radius, fill));
		}
	}
}

/// Hands the selected row to the enclosing [`GlideGroup`]; false when there is none and the
/// row should paint its own selection.
pub(crate) fn glide_report(ui: &Ui, rect: Rect) -> bool {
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
	/// Where a zooming layer (the media viewer) came from, for as long as it stays open.
	origins: HashMap<LayerId, Rect>,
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
	/// (Origin, target) for a layer that zooms out of the rect it was opened from.
	zoom: Option<(Rect, Rect)>,
}

struct Ghost {
	order: Order,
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
		Order::Foreground | Order::Middle => Some((0.94, 2.4)),
		Order::Tooltip => Some((0.96, 1.3)),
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

/// Maps `target` onto the rect `p` of the way from `origin` to it (uniform scale by width).
fn zoom_transform(origin: Rect, target: Rect, p: f32) -> TSTransform {
	let current = Rect::from_min_max(origin.min.lerp(target.min, p), origin.max.lerp(target.max, p));
	let scale = (current.width() / target.width().max(1.0)).max(0.01);
	TSTransform::new(current.center().to_vec2() - target.center().to_vec2() * scale, scale)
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
		let base = ctx.global_style().animation_time;
		if base <= 0.0 {
			self.origins.clear();
			self.sides.clear();
			self.opened.clear();
			self.last.clear();
			self.ghosts.clear();
			self.frame = None;
			self.crossfade = None;
			return;
		}
		let now = ctx.input(|input| input.time);
		let screen = ctx.content_rect();
		let mut animating = self.focus_ring(&ctx, now);
		let layers: Vec<LayerId> = ctx.memory(|memory| {
			memory
				.layer_ids()
				.filter(|layer| entrance(layer.order).is_some())
				.collect()
		});
		let mut present = HashSet::new();
		let mut dialog = false;
		for layer in layers {
			let Some(mut snapshot) = ctx.graphics(|graphics| snapshot(graphics, layer, screen))
			else {
				continue;
			};
			present.insert(layer);
			dialog |= snapshot.backdrop > 0;
			let start = *self.opened.entry(layer).or_insert(now);
			let target = ctx.data_mut(|data| {
				let key = Id::unique("zoom-target").with(layer);
				let target = data.get_temp::<Rect>(key);
				data.remove::<Rect>(key);
				target
			});
			if start == now
				&& target.is_some()
				&& let Some((origin, at)) =
					ctx.data_mut(|data| {
						let key = Id::unique("zoom-origin");
						let origin = data.get_temp::<(Rect, f64)>(key);
						data.remove::<(Rect, f64)>(key);
						origin
					})
				&& now - at < 0.6
			{
				self.origins.insert(layer, origin);
			}
			snapshot.zoom = self.origins.get(&layer).copied().zip(target);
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
			let (from, length) = entrance(layer.order).unwrap_or((1.0, 1.0));
			let length = if snapshot.zoom.is_some() { 2.6 } else { length };
			let t = ((now - start) as f32 / (base * length)).clamp(0.0, 1.0);
			if t < 1.0 {
				animating = true;
				let eased = expo_out(t);
				let scale = egui::lerp(from..=1.0, eased);
				let rise = if snapshot.backdrop > 0 { 12.0 } else { -6.0 } * (1.0 - eased);
				let transform = match snapshot.zoom {
					Some((origin, target)) => zoom_transform(origin, target, eased),
					None if side != 0.0 => {
						let edge = if side > 0.0 { bounds.left_center() } else { bounds.right_center() };
						TSTransform::new(
							edge.to_vec2() * (1.0 - scale) + egui::vec2(-10.0 * side * (1.0 - eased), 0.0),
							scale,
						)
					}
					None => TSTransform::new(
						anchor(&snapshot).to_vec2() * (1.0 - scale) + egui::vec2(0.0, rise),
						scale,
					),
				};
				ctx.graphics_mut(|graphics| {
					let list = graphics.entry(layer);
					let end = list.next_idx();
					let first = egui::layers::ShapeIdx(snapshot.backdrop);
					list.transform_after_rounding_range(first, end, transform);
				});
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
			if let Some(snapshot) = self.last.remove(&layer) {
				self.serial += 1;
				self.ghosts.push(Ghost {
					order: layer.order,
					snapshot,
					start: now,
					serial: self.serial,
				});
			}
		}
		// Exits are quicker than entrances.
		let exit = f64::from(base * 1.2);
		self.ghosts.retain(|ghost| now - ghost.start < exit);
		for ghost in &self.ghosts {
			animating = true;
			let t = expo_out(((now - ghost.start) / exit) as f32);
			let scale = 1.0 - 0.04 * t;
			// A zoomed layer shrinks back into the rect it came from.
			let transform = match ghost.snapshot.zoom {
				Some((origin, target)) => zoom_transform(origin, target, 1.0 - t),
				None => TSTransform::new(anchor(&ghost.snapshot).to_vec2() * (1.0 - scale), scale),
			};
			// Not in the area order, so egui paints it after the live layers of its order.
			let layer = LayerId::new(ghost.order, Id::unique(("melon-ghost", ghost.serial)));
			ctx.graphics_mut(|graphics| {
				let list = graphics.entry(layer);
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
			});
		}
		animating |= self.theme_crossfade(&ctx, now, base, dialog);
		if animating {
			ctx.request_repaint();
		}
	}
}

impl Layers {
	/// Fades last frame's paint out over this one when the theme, preset or accent changes.
	fn theme_crossfade(&mut self, ctx: &Context, now: f64, base: f32, dialog: bool) -> bool {
		let colors = crate::design::palette_for(ctx);
		let key = [colors.chat, colors.sidebar, colors.raised, colors.text, colors.accent]
			.iter()
			.flat_map(|color| color.to_array())
			.fold(ctx.theme() as u64, |hash, byte| hash.wrapping_mul(31) ^ u64::from(byte));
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
				for order in [Order::Background, Order::Middle, Order::Foreground, Order::Tooltip] {
					let background = (order == Order::Background).then(LayerId::background);
					for layer in background.into_iter().chain(ids.iter().copied().filter(|layer| {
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
		let t = ((now - start) as f32 / (base * 2.4)).clamp(0.0, 1.0);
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
		const MOVE: f64 = 0.24;
		const HOLD: f64 = 0.35;
		const FADE: f64 = 0.3;
		let age = now - start;
		if age > MOVE + HOLD + FADE {
			self.focus_glide = None;
			return false;
		}
		let t = expo_out((age / MOVE) as f32);
		let rect = Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t)).expand(2.0);
		let fade = 1.0 - ((age - MOVE - HOLD) / FADE).clamp(0.0, 1.0) as f32;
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
				value = spring(ui.ctx(), id, if frame == 0 { 0.0 } else { 100.0 }, 0.3);
				// A second read in the same pass must not step the spring again.
				assert_eq!(spring(ui.ctx(), id, 100.0, 0.3), value);
			})
			.drop_without_applying_deltas();
		}
		assert_eq!(value, 100.0);
	}
}
