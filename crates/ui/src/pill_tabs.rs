//! Pill Morph Tabs: a segmented capsule whose active pill glides between items.
//!
//! One pill background travels between tabs, morphing its position *and* its size on a
//! lightly underdamped spring: the leading edge runs ahead of the trailing one, so the pill
//! stretches in flight and settles back onto the chosen tab. The track is a hairline capsule
//! over a glass-friendly fill, labels cross-fade from muted to high contrast, and hovering an
//! inactive tab adds a soft wake that never competes with the active pill.
//!
//! Motion is gated through [`crate::motion::Fx::Highlights`], so the built-in Animations
//! plugin, its Highlights switch, OS Reduce Motion and `MELON_REDUCE_MOTION=1` all snap the
//! pill instead of animating it. Once settled the spring stops asking for repaints, so an
//! idle tab bar costs no frames.
//!
//! Horizontal bars (`pill_tabs`) flow onto extra rows when the labels do not fit, and
//! `vertical_pill_tabs` gives a settings-style navigation rail. Both return the item the
//! owner picked, and both take keyboard focus: arrows move the selection, Home and End jump
//! to the ends.

use egui::{
	Color32, FontId, Id, Key, Modifiers, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::{design, icons, motion};

/// Height of one tab row.
const ROW: f32 = 32.0;
/// Horizontal breathing room inside a tab, either side of its content.
const TAB_PADDING: f32 = 12.0;
/// Inset of the items inside the capsule track.
const TRACK_PADDING: f32 = 4.0;
/// Gap between tabs on one row of a horizontal bar.
const COLUMN_GAP: f32 = 4.0;
/// Gap between rows of a vertical bar, or of a wrapped horizontal bar.
const ROW_GAP: f32 = 2.0;
/// A tab never shrinks below this, even with a very short label.
const MIN_TAB_WIDTH: f32 = 48.0;
/// Leading glyph box.
const ICON_BOX: f32 = 16.0;
const ICON_GAP: f32 = 7.0;
const BADGE_GAP: f32 = 6.0;
const BADGE_HEIGHT: f32 = 16.0;

/// One item in a pill tab bar: a label, and optionally a leading icon and a count badge.
#[derive(Clone, Copy, Debug)]
pub struct PillTab<'a> {
	label: &'a str,
	icon: Option<icons::Icon>,
	badge: Option<usize>,
	enabled: bool,
	indent: f32,
}

impl<'a> PillTab<'a> {
	pub fn new(label: &'a str) -> Self {
		Self {
			label,
			icon: None,
			badge: None,
			enabled: true,
			indent: 0.0,
		}
	}

	/// Shows `icon` before the label.
	pub fn icon(mut self, icon: icons::Icon) -> Self {
		self.icon = Some(icon);
		self
	}

	/// Trails the label with a count; a count of zero draws no badge.
	pub fn badge(mut self, count: usize) -> Self {
		self.badge = (count > 0).then_some(count);
		self
	}

	/// A disabled tab keeps its place but cannot be picked or focused.
	pub fn enabled(mut self, enabled: bool) -> Self {
		self.enabled = enabled;
		self
	}

	/// Nests the row under its parent in a vertical rail: the pill and the label move in.
	pub fn indent(mut self, indent: f32) -> Self {
		self.indent = indent.max(0.0);
		self
	}
}

/// What a pill tab bar reported this frame.
pub struct PillTabsResponse {
	/// The capsule track as a whole.
	pub response: Response,
	/// The index the owner picked: a click, or an arrow key while a tab had focus. Clicking
	/// the tab that is already selected reports nothing, so callers can treat it as a change.
	pub picked: Option<usize>,
}

/// A horizontal segmented bar whose active pill morphs between tabs.
///
/// `selected` is the tab to highlight; `None` leaves the bar without a pill. The bar
/// shrink-wraps to one row when the labels fit and flows onto more rows when they do not.
pub fn pill_tabs(
	ui: &mut Ui,
	id_salt: impl egui::AsIdSalt,
	tabs: &[PillTab<'_>],
	selected: Option<usize>,
) -> PillTabsResponse {
	let id = ui.make_persistent_id(id_salt);
	bar(ui, id, tabs, selected, false)
}

/// A vertical segmented rail whose active pill morphs between rows.
///
/// Rows fill the available width and read left to right like a settings navigation list.
pub fn vertical_pill_tabs(
	ui: &mut Ui,
	id_salt: impl egui::AsIdSalt,
	tabs: &[PillTab<'_>],
	selected: Option<usize>,
) -> PillTabsResponse {
	let id = ui.make_persistent_id(id_salt);
	bar(ui, id, tabs, selected, true)
}

/// A tab laid out and measured, ready to interact with and paint.
struct Item {
	rect: Rect,
	label: std::sync::Arc<egui::Galley>,
	badge: Option<std::sync::Arc<egui::Galley>>,
	icon: Option<icons::Icon>,
	/// Width taken by the leading glyph and the gap after it.
	icon_width: f32,
	/// Width taken by the badge and the gap before it.
	badge_width: f32,
	enabled: bool,
}

fn label_job(text: &str, font: &FontId, max_width: f32) -> egui::text::LayoutJob {
	let mut job = egui::text::LayoutJob::simple_singleline(
		text.to_owned(),
		font.clone(),
		Color32::PLACEHOLDER,
	);
	job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(8.0));
	job
}

fn bar(
	ui: &mut Ui,
	id: Id,
	tabs: &[PillTab<'_>],
	selected: Option<usize>,
	vertical: bool,
) -> PillTabsResponse {
	let colors = design::palette(ui);
	let enabled_ui = ui.is_enabled();
	let font = FontId::new(13.0, design::medium_family(ui.ctx()));
	let badge_font = FontId::new(11.0, design::semibold_family(ui.ctx()));
	let width = ui.available_width();
	let width = if width.is_finite() {
		width.max(0.0)
	} else {
		4096.0
	};
	if tabs.is_empty() {
		let (_, response) = ui.allocate_exact_size(Vec2::ZERO, Sense::hover());
		return PillTabsResponse {
			response,
			picked: None,
		};
	}

	// Badges are fixed-size, so measure them first and give the rest of the row to the label.
	let badges: Vec<(Option<std::sync::Arc<egui::Galley>>, f32)> = tabs
		.iter()
		.map(|tab| {
			let badge = tab.badge.map(|count| {
				ui.painter().layout_no_wrap(
					count.min(99).to_string(),
					badge_font.clone(),
					Color32::WHITE,
				)
			});
			let width = badge
				.as_ref()
				.map_or(0.0, |badge| badge.size().x.max(8.0) + 8.0 + BADGE_GAP);
			(badge, width)
		})
		.collect();

	let inner_width = (width - 2.0 * TRACK_PADDING).max(ROW);
	let mut items = Vec::with_capacity(tabs.len());
	let mut x = TRACK_PADDING;
	let mut y = TRACK_PADDING;
	let mut rows = 1;
	for (index, tab) in tabs.iter().enumerate() {
		let icon_width = if tab.icon.is_some() {
			ICON_BOX + ICON_GAP
		} else {
			0.0
		};
		let badge_width = badges[index].1;
		let indent = if vertical {
			tab.indent.min(inner_width / 2.0)
		} else {
			0.0
		};
		let text_max =
			(inner_width - indent - 2.0 * TAB_PADDING - icon_width - badge_width).max(8.0);
		let label = ui
			.painter()
			.layout_job(label_job(tab.label, &font, text_max));
		let natural = label.size().x + icon_width + badge_width + 2.0 * TAB_PADDING;
		let tab_width = natural.max(MIN_TAB_WIDTH).min(inner_width);
		if vertical {
			let rect = Rect::from_min_size(
				egui::pos2(TRACK_PADDING + indent, y),
				egui::vec2(inner_width - indent, ROW),
			);
			y += ROW + ROW_GAP;
			// The track height comes from `rows`; leaving it at 1 let later rows overlap the next widget.
			rows = index + 1;
			items.push(Item {
				rect,
				label,
				badge: badges[index].0.clone(),
				icon: tab.icon,
				icon_width,
				badge_width,
				enabled: tab.enabled,
			});
		} else {
			// Flow onto another row when this tab no longer fits beside the previous one.
			if x > TRACK_PADDING && x + tab_width > TRACK_PADDING + inner_width {
				x = TRACK_PADDING;
				y += ROW + ROW_GAP;
				rows += 1;
			}
			let rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(tab_width, ROW));
			x += tab_width + COLUMN_GAP;
			items.push(Item {
				rect,
				label,
				badge: badges[index].0.clone(),
				icon: tab.icon,
				icon_width,
				badge_width,
				enabled: tab.enabled,
			});
		}
	}
	let size = if vertical {
		egui::vec2(
			width,
			2.0 * TRACK_PADDING + rows as f32 * ROW + (rows as f32 - 1.0) * ROW_GAP,
		)
	} else {
		let content = x - COLUMN_GAP + TRACK_PADDING;
		egui::vec2(
			if rows == 1 { content.min(width) } else { width },
			2.0 * TRACK_PADDING + rows as f32 * ROW + (rows as f32 - 1.0) * ROW_GAP,
		)
	};
	let (track, base) = ui.allocate_exact_size(size, Sense::hover());
	for item in &mut items {
		item.rect = item.rect.translate(track.min.to_vec2());
	}

	let responses: Vec<Response> = items
		.iter()
		.enumerate()
		.map(|(index, item)| {
			let response = ui.interact(item.rect, id.with(("tab", index)), Sense::click());
			let active = selected == Some(index);
			response.widget_info(|| {
				egui::WidgetInfo::selected(
					egui::Role::Tab,
					enabled_ui && item.enabled,
					active,
					tabs[index].label,
				)
			});
			response
		})
		.collect();

	let picked = pick(ui, id, tabs, &responses, selected);
	Canvas {
		ui,
		id,
		track,
		radius: if rows == 1 { size.y / 2.0 } else { 14.0 },
		vertical,
		colors,
		items: &items,
		responses: &responses,
		selected,
		enabled: enabled_ui,
	}
	.paint();
	PillTabsResponse {
		response: base,
		picked,
	}
}

/// Reads clicks and arrow keys into the index the owner picked.
fn pick(
	ui: &Ui,
	id: Id,
	tabs: &[PillTab<'_>],
	responses: &[Response],
	selected: Option<usize>,
) -> Option<usize> {
	let mut picked = None;
	for (index, response) in responses.iter().enumerate() {
		if tabs[index].enabled && response.clicked() && selected != Some(index) {
			picked = Some(index);
		}
	}
	let Some(from) = responses.iter().position(Response::has_focus) else {
		return picked;
	};
	// A focused tab owns the arrow keys, so the surrounding scroll area does not also jump.
	let (next, previous, first, last) = ui.input_mut(|input| {
		(
			input.consume_key(Modifiers::NONE, Key::ArrowRight)
				|| input.consume_key(Modifiers::NONE, Key::ArrowDown),
			input.consume_key(Modifiers::NONE, Key::ArrowLeft)
				|| input.consume_key(Modifiers::NONE, Key::ArrowUp),
			input.consume_key(Modifiers::NONE, Key::Home),
			input.consume_key(Modifiers::NONE, Key::End),
		)
	});
	let count = responses.len();
	let target = if next {
		Some((from + 1) % count)
	} else if previous {
		Some((from + count - 1) % count)
	} else if first {
		Some(0)
	} else if last {
		Some(count - 1)
	} else {
		None
	};
	if next || previous || first || last {
		// egui answers the same keys with a focus move of its own, applied after this pass.
		// The strip already moved focus to the tab it picked, so cancel that pending move:
		// otherwise one press would jump two tabs and the pill would lag a tab behind focus.
		ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
	}
	if let Some(target) = target.filter(|target| tabs[*target].enabled) {
		ui.memory_mut(|memory| memory.request_focus(id.with(("tab", target))));
		if selected != Some(target) {
			return Some(target);
		}
	}
	picked
}

struct Canvas<'a> {
	ui: &'a Ui,
	id: Id,
	track: Rect,
	radius: f32,
	vertical: bool,
	colors: design::Palette,
	items: &'a [Item],
	responses: &'a [Response],
	selected: Option<usize>,
	enabled: bool,
}

impl Canvas<'_> {
	fn paint(&self) {
		let ui = self.ui;
		let painter = ui.painter();
		let glass = design::liquid_glass();
		let dark = ui.visuals().dark_mode;
		let pill_radius = (self.radius - TRACK_PADDING).max(4.0);
		let (fill, mut edge) = design::glass(ui, self.colors.base);
		if edge.width <= 0.0 {
			edge = Stroke::new(1.0, self.colors.border);
		}
		painter.rect_filled(self.track, self.radius, fill);
		painter.rect_stroke(self.track, self.radius, edge, StrokeKind::Inside);

		// Hover wakes first, so the travelling pill always paints over them.
		let lit: Vec<f32> = self
			.items
			.iter()
			.enumerate()
			.map(|(index, item)| {
				let active = self.selected == Some(index);
				let hot = self.enabled
					&& item.enabled
					&& (self.responses[index].hovered() || self.responses[index].has_focus());
				let lit = motion::hover(
					ui,
					motion::Fx::Hover,
					self.responses[index].id.with("hover"),
					hot && !active,
					2.0,
				);
				if lit > 0.0 {
					painter.rect_filled(
						item.rect,
						pill_radius,
						self.colors.hover.gamma_multiply(lit),
					);
				}
				lit
			})
			.collect();

		if let Some(index) = self.selected.filter(|index| *index < self.items.len()) {
			let target = self.items[index].rect;
			let shown = morph(ui.ctx(), self.id.with("pill"), target);
			if shown.width() > 0.0 && shown.height() > 0.0 {
				if !glass {
					painter.add(
						egui::epaint::Shadow {
							offset: [0, 1],
							blur: 6,
							spread: 0,
							color: Color32::from_black_alpha(if dark { 70 } else { 42 }),
						}
						.as_shape(shown, pill_radius),
					);
				}
				painter.rect_filled(
					shown,
					pill_radius,
					design::mix(self.colors.selected, self.colors.accent, 0.14),
				);
				painter.rect_stroke(
					shown,
					pill_radius,
					Stroke::new(1.0, self.colors.accent.gamma_multiply(0.32)),
					StrokeKind::Inside,
				);
				if glass {
					design::paint_specular_top_edge(painter, shown, pill_radius, dark);
				}
			}
		}

		for (index, item) in self.items.iter().enumerate() {
			let response = &self.responses[index];
			let active = self.selected == Some(index);
			// The active label lifts to full contrast as the pill arrives, and falls back.
			let on = motion::state(
				ui,
				motion::Fx::Highlights,
				response.id.with("on"),
				active,
				1.6,
			);
			let mut color = design::mix(self.colors.muted, self.colors.text_strong, on);
			if !self.enabled || !item.enabled {
				color = self.colors.muted.gamma_multiply(0.6);
			} else if lit[index] > 0.0 {
				color = design::mix(color, self.colors.text, lit[index]);
			}
			let content = item.icon_width + item.label.size().x + item.badge_width;
			let mut x = if self.vertical {
				item.rect.left() + TAB_PADDING
			} else {
				item.rect.center().x - content / 2.0
			};
			if let Some(icon) = item.icon {
				let glyph = Rect::from_center_size(
					egui::pos2(x + ICON_BOX / 2.0, item.rect.center().y),
					Vec2::splat(ICON_BOX),
				);
				icons::paint(painter, icon, glyph, color);
				x += ICON_BOX + ICON_GAP;
			}
			painter.galley_with_override_text_color(
				egui::pos2(x, item.rect.center().y - item.label.size().y / 2.0),
				item.label.clone(),
				color,
			);
			x += item.label.size().x;
			if let Some(badge) = &item.badge {
				x += BADGE_GAP;
				let width = item.badge_width - BADGE_GAP;
				let pill = Rect::from_min_size(
					egui::pos2(x, item.rect.center().y - BADGE_HEIGHT / 2.0),
					egui::vec2(width, BADGE_HEIGHT),
				);
				let fill = if item.enabled {
					self.colors.badge_fill()
				} else {
					self.colors.muted
				};
				painter.rect_filled(pill, BADGE_HEIGHT / 2.0, fill);
				painter.galley_with_override_text_color(
					pill.center() - badge.size() / 2.0,
					badge.clone(),
					Color32::WHITE,
				);
			}
			if response.has_focus() {
				painter.rect_stroke(
					item.rect.shrink(1.0),
					pill_radius,
					Stroke::new(1.5, self.colors.accent.gamma_multiply(0.85)),
					StrokeKind::Inside,
				);
			}
		}
	}
}

/// Spring state of the travelling pill: one value and velocity per edge.
#[derive(Clone, Copy)]
struct Morph {
	value: [f32; 4],
	velocity: [f32; 4],
	time: f64,
}

/// Where the pill shows this frame on its way to `target`.
///
/// The leading edge gets the shorter spring and the trailing edge the longer one, so the
/// pill stretches in flight the way a physical object does. A pill that has not been drawn
/// for a while snaps instead of flying in from where it was last seen, and with motion off
/// (Animations plugin, Highlights switch, Reduce Motion) it sits on the target at once.
fn morph(ctx: &egui::Context, id: Id, target: Rect) -> Rect {
	let now = ctx.input(|input| input.time);
	let goal = [target.left(), target.top(), target.right(), target.bottom()];
	let fresh = Morph {
		value: goal,
		velocity: [0.0; 4],
		time: now,
	};
	let mut state = ctx.data_mut(|data| *data.get_temp_mut_or(id, fresh));
	let support = (now - state.time) as f32;
	if !motion::on(ctx, motion::Fx::Highlights) || support > 0.25 {
		ctx.data_mut(|data| data.insert_temp(id, fresh));
		return target;
	}
	if support <= 0.0 {
		return edges(state.value);
	}
	let rate = motion::speed(ctx);
	let (fast, slow, still) = (0.20, 0.30, 0.26);
	let mut spring = [still; 4];
	let dx = target.center().x - (state.value[0] + state.value[2]) / 2.0;
	if dx > 0.5 {
		spring[0] = slow;
		spring[2] = fast;
	} else if dx < -0.5 {
		spring[0] = fast;
		spring[2] = slow;
	}
	let dy = target.center().y - (state.value[1] + state.value[3]) / 2.0;
	if dy > 0.5 {
		spring[1] = slow;
		spring[3] = fast;
	} else if dy < -0.5 {
		spring[1] = fast;
		spring[3] = slow;
	}
	let mut moving = false;
	for edge in 0..4 {
		moving |= step(
			&mut state.value[edge],
			&mut state.velocity[edge],
			goal[edge],
			spring[edge],
			rate,
			support,
		);
	}
	state.time = now;
	ctx.data_mut(|data| data.insert_temp(id, state));
	if moving {
		ctx.request_repaint();
	}
	edges(state.value)
}

/// Advances one edge by `support` seconds in fixed sub-steps, snapping once it has arrived.
fn step(
	value: &mut f32,
	velocity: &mut f32,
	goal: f32,
	response: f32,
	rate: f32,
	support: f32,
) -> bool {
	let omega = std::f32::consts::TAU / (response / rate).max(0.05);
	let (stiffness, damping) = (omega * omega, 2.0 * 0.78 * omega);
	let steps = (support * 240.0).ceil().max(1.0);
	let delta = support / steps;
	let (mut next_value, mut next_velocity) = (*value, *velocity);
	for _ in 0..steps as u32 {
		next_velocity += (stiffness * (goal - next_value) - damping * next_velocity) * delta;
		next_value += next_velocity * delta;
	}
	if (goal - next_value).abs() < 0.25 && next_velocity.abs() < 0.5 {
		*value = goal;
		*velocity = 0.0;
		false
	} else {
		*value = next_value;
		*velocity = next_velocity;
		true
	}
}

fn edges([left, top, right, bottom]: [f32; 4]) -> Rect {
	Rect::from_min_max(
		egui::pos2(left.min(right), top.min(bottom)),
		egui::pos2(left.max(right), top.max(bottom)),
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
		fn walk(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
			match shape {
				egui::Shape::Text(text) => out.push((
					text.galley.job.text.clone(),
					Rect::from_min_size(text.pos, text.galley.size()),
				)),
				egui::Shape::Vec(shapes) => {
					for shape in shapes {
						walk(shape, out);
					}
				}
				_ => {}
			}
		}
		let mut out = Vec::new();
		for shape in shapes {
			walk(&shape.shape, &mut out);
		}
		out
	}

	struct Frame {
		picked: Option<usize>,
		delay: std::time::Duration,
		track: Rect,
		texts: Vec<(String, Rect)>,
	}

	fn render(
		ctx: &egui::Context,
		width: f32,
		tabs: &[PillTab<'_>],
		selected: Option<usize>,
		events: Vec<egui::Event>,
		time: f64,
	) -> Frame {
		let mut picked = None;
		let mut track = Rect::NOTHING;
		let output = ctx.run_ui(
			egui::RawInput {
				screen_rect: Some(Rect::from_min_size(
					egui::Pos2::ZERO,
					egui::vec2(width, 600.0),
				)),
				time: Some(time),
				events,
				focused: true,
				..Default::default()
			},
			|ui| {
				let response = pill_tabs(ui, "pill-tabs-test", tabs, selected);
				picked = response.picked;
				track = response.response.rect;
			},
		);
		let delay = output
			.viewport_output
			.get(&egui::ViewportId::ROOT)
			.map_or(std::time::Duration::MAX, |viewport| viewport.repaint_delay);
		let texts = texts(&output.shapes);
		output.drop_without_applying_deltas();
		Frame {
			picked,
			delay,
			track,
			texts,
		}
	}

	/// The pill leaves its old tab, stretches past its resting width in flight, and lands
	/// exactly on the new one.
	#[test]
	fn pill_stretches_in_flight_and_lands_on_target() {
		let ctx = egui::Context::default();
		let id = Id::unique("morph");
		let from = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(80.0, 32.0));
		let to = Rect::from_min_size(egui::pos2(120.0, 0.0), egui::vec2(80.0, 32.0));
		let mut widths = Vec::new();
		let mut rect = from;
		for frame in 0..=60 {
			let output = ctx.run_ui(
				egui::RawInput {
					time: Some(f64::from(frame) / 60.0),
					..Default::default()
				},
				|ui| rect = morph(ui.ctx(), id, if frame == 0 { from } else { to }),
			);
			output.drop_without_applying_deltas();
			widths.push(rect.width());
		}
		assert!(
			widths.iter().any(|width| *width > 82.0),
			"the leading edge runs ahead: {widths:?}"
		);
		assert!(
			widths.iter().any(|width| *width > 80.0 && *width < 200.0),
			"and it is still travelling for a while: {widths:?}"
		);
		assert_eq!(rect, to, "settles exactly on the chosen tab");
	}

	/// The whole bar settles and then asks for no more frames: a still tab bar is free.
	#[test]
	fn settled_bar_requests_no_repaints() {
		let ctx = egui::Context::default();
		let tabs = [
			PillTab::new("One"),
			PillTab::new("Two"),
			PillTab::new("Three"),
		];
		let mut time = 0.0;
		let mut frame = |selected: usize| {
			let frame = render(&ctx, 400.0, &tabs, Some(selected), Vec::new(), time);
			time += 1.0 / 60.0;
			frame
		};
		frame(0);
		for _ in 0..120 {
			frame(2);
		}
		assert_eq!(
			frame(2).delay,
			std::time::Duration::MAX,
			"a settled pill requests no repaint"
		);
	}

	/// With motion off the pill is already on its target on the frame the selection changes,
	/// and no repaint is requested.
	#[test]
	fn reduced_motion_snaps_the_pill() {
		let ctx = egui::Context::default();
		ctx.global_style_mut(|style| style.animation_time = 0.0);
		let id = Id::unique("snap");
		let from = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(80.0, 32.0));
		let to = Rect::from_min_size(egui::pos2(120.0, 0.0), egui::vec2(80.0, 32.0));
		let mut rect = from;
		let mut delay = std::time::Duration::ZERO;
		for frame in 0..3 {
			let output = ctx.run_ui(
				egui::RawInput {
					time: Some(f64::from(frame) / 60.0),
					..Default::default()
				},
				|ui| rect = morph(ui.ctx(), id, if frame == 0 { from } else { to }),
			);
			delay = output
				.viewport_output
				.get(&egui::ViewportId::ROOT)
				.map_or(std::time::Duration::MAX, |viewport| viewport.repaint_delay);
			output.drop_without_applying_deltas();
		}
		assert_eq!(rect, to, "no tween when motion is off");
		assert_eq!(delay, std::time::Duration::MAX, "and no repaint either");
	}

	/// A click lands on the tab whose label is under the pointer, and only reports a change.
	#[test]
	fn clicks_hit_the_painted_label_and_report_changes_only() {
		let ctx = egui::Context::default();
		let tabs = [
			PillTab::new("Alpha"),
			PillTab::new("Beta"),
			PillTab::new("Gamma"),
		];
		let mut time = 0.0;
		let click = |selected: usize, label: &str, time: &mut f64| {
			let located = render(&ctx, 420.0, &tabs, Some(selected), Vec::new(), *time);
			*time += 1.0 / 60.0;
			let position = located
				.texts
				.iter()
				.find(|(text, _)| text == label)
				.map(|(_, rect)| rect.center())
				.expect("label is painted");
			let button = |pressed| egui::Event::PointerButton {
				pos: position,
				button: egui::PointerButton::Primary,
				pressed,
				modifiers: Default::default(),
			};
			render(
				&ctx,
				420.0,
				&tabs,
				Some(selected),
				vec![egui::Event::PointerMoved(position), button(true)],
				*time,
			);
			*time += 1.0 / 60.0;
			let frame = render(
				&ctx,
				420.0,
				&tabs,
				Some(selected),
				vec![button(false)],
				*time,
			);
			*time += 1.0 / 60.0;
			frame
		};
		assert_eq!(click(0, "Beta", &mut time).picked, Some(1));
		assert_eq!(
			click(1, "Beta", &mut time).picked,
			None,
			"clicking the active tab reports nothing"
		);
		assert_eq!(click(1, "Alpha", &mut time).picked, Some(0));
	}

	/// Arrow keys walk the strip that holds focus, wrapping at both ends, and Home/End
	/// jump to the ends.
	#[test]
	fn arrow_keys_move_focus_and_selection() {
		let ctx = egui::Context::default();
		let tabs = [
			PillTab::new("One"),
			PillTab::new("Two"),
			PillTab::new("Three"),
		];
		let press = |key| egui::Event::Key {
			key,
			physical_key: None,
			pressed: true,
			repeat: false,
			modifiers: Default::default(),
		};
		let mut time = 0.0;
		let at = |selected: usize, events: Vec<egui::Event>, time: &mut f64| {
			let frame = render(&ctx, 400.0, &tabs, Some(selected), events, *time);
			*time += 1.0 / 60.0;
			frame
		};
		// Tab focuses the first pill; egui applies that focus on the following pass.
		at(0, Vec::new(), &mut time);
		at(0, vec![press(egui::Key::Tab)], &mut time);
		at(0, Vec::new(), &mut time);
		assert_eq!(
			at(0, vec![press(egui::Key::ArrowRight)], &mut time).picked,
			Some(1),
			"right arrow picks the next tab"
		);
		at(1, Vec::new(), &mut time);
		assert_eq!(
			at(1, vec![press(egui::Key::ArrowLeft)], &mut time).picked,
			Some(0),
			"left arrow returns to the previous tab"
		);
		at(0, Vec::new(), &mut time);
		assert_eq!(
			at(0, vec![press(egui::Key::End)], &mut time).picked,
			Some(2),
			"End jumps to the last tab"
		);
	}

	/// A long bar wraps instead of overflowing, and every label stays inside the track.
	#[test]
	fn wrapped_bar_stays_inside_the_available_width() {
		let ctx = egui::Context::default();
		let tabs = [
			PillTab::new("Direct"),
			PillTab::new("System proxy"),
			PillTab::new("Automatic"),
			PillTab::new("DPI bypass"),
			PillTab::new("Cloudflare WARP"),
			PillTab::new("Custom proxy"),
		];
		let frame = render(&ctx, 240.0, &tabs, Some(2), Vec::new(), 0.0);
		assert!(
			frame.track.width() <= 240.0,
			"the track fits its width: {:?}",
			frame.track
		);
		let rows: std::collections::BTreeSet<i32> = frame
			.texts
			.iter()
			.map(|(_, rect)| (rect.center().y / 8.0).round() as i32)
			.collect();
		assert!(
			rows.len() > 1,
			"six long labels wrap onto more than one row"
		);
		for (label, rect) in &frame.texts {
			assert!(
				frame.track.contains_rect(*rect),
				"{label} is painted inside the track ({rect:?} in {:?})",
				frame.track
			);
		}
	}

	/// The vertical rail stacks full-width rows and keeps every label inside its track.
	#[test]
	fn vertical_rail_stacks_rows_inside_the_track() {
		let ctx = egui::Context::default();
		let tabs = [
			PillTab::new("Account"),
			PillTab::new("Profile"),
			PillTab::new("Storage"),
		];
		let mut track = Rect::NOTHING;
		let mut available = 0.0;
		let output = ctx.run_ui(
			egui::RawInput {
				screen_rect: Some(Rect::from_min_size(
					egui::Pos2::ZERO,
					egui::vec2(220.0, 600.0),
				)),
				..Default::default()
			},
			|ui| {
				available = ui.available_width();
				let response = vertical_pill_tabs(ui, "rail", &tabs, Some(1));
				track = response.response.rect;
			},
		);
		let labels = texts(&output.shapes);
		output.drop_without_applying_deltas();
		let expected = 2.0 * TRACK_PADDING + 3.0 * ROW + 2.0 * ROW_GAP;
		assert!(
			(track.width() - available).abs() < 0.5,
			"rows fill the rail"
		);
		assert!((track.height() - expected).abs() < 0.5, "one row per tab");
		assert_eq!(labels.len(), 3, "every label is painted once");
		for (label, rect) in &labels {
			assert!(track.contains_rect(*rect), "{label} stays in the rail");
		}
	}
}
