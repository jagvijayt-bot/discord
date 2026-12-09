//! Transient notices: one outcome, stated once, that then leaves on its own.
//!
//! A status line has no natural end, so a failed action strands its text in the chrome
//! until something unrelated overwrites it. Every toast here carries a deadline instead,
//! which is the whole point of the type: nothing pushed can outlive it. Hovering holds
//! the deadline open so a notice cannot expire out from under someone reading it.
//!
//! Colours, icons and severities come from [`crate::design`], so a toast and an inline
//! [`crate::design::notice`] read as the same message in two places.
use crate::{design, icons};
use egui::{Align2, Stroke};

/// How long a toast rests on screen once drawn. Problems outlast pleasantries.
fn lifetime(level: design::Level) -> f64 {
	match level {
		design::Level::Info | design::Level::Success => 4.0,
		design::Level::Warning => 6.0,
		design::Level::Error => 7.5,
	}
}
/// Trailing fade, counted inside the lifetime.
const FADE: f64 = 0.22;
/// Entry fade and slide; a handful of frames, then the toast is a still image again.
const APPEAR: f64 = 0.18;
const SLIDE: f32 = 12.0;
/// Leaving toasts drift this far right while they fade; the rest of the stack springs up.
const EXIT: f32 = 28.0;
/// Resting stack: each older card sits a little lower and a touch smaller, so the newest
/// card reads as the front of a small deck.
const OVERLAP: f32 = 11.0;
const SHRINK: f32 = 0.045;
/// A horizontal drag past this many points dismisses.
const SWIPE_DISMISS: f32 = 72.0;
/// Older notices are dropped past this. A stack of toasts is just a status line again.
const MAX: usize = 3;
/// Longest line before the text wraps; shorter notices shrink the card to fit.
const TEXT_WIDTH: f32 = 340.0;
const BADGE: f32 = 24.0;
const RADIUS: u8 = 10;
const GAP: f32 = 8.0;

struct Toast {
	id: u64,
	level: design::Level,
	text: String,
	/// Optional trailing action, such as "Leave" on a rejoin notice.
	action: Option<String>,
	/// Deadline, set on the first frame this toast is actually drawn so one pushed while
	/// another view is up does not expire unseen.
	deadline: Option<f64>,
	/// First frame drawn, for the entry animation.
	shown: Option<f64>,
	/// Dismissed: fading out, so hovering no longer holds it.
	leaving: bool,
	/// Pointer rested on it last frame, for the hover expansion.
	hovered: bool,
	/// Settled card height, for the expanded stack layout.
	height: f32,
	/// Horizontal drag accumulated this gesture, in points.
	swipe: f32,
	/// Dragging right now, so the card follows the pointer without spring lag.
	dragging: bool,
	/// A released swipe returning to rest: (distance, start time).
	swipe_release: Option<(f32, f64)>,
}

#[derive(Default)]
pub struct Toasts {
	items: Vec<Toast>,
	next_id: u64,
	/// An action button was pressed since the host last asked.
	action_clicked: bool,
}

impl Toasts {
	/// States `text` briefly. Repeating a notice that is still on screen restarts its
	/// deadline rather than stacking a copy, so a repeated failure reads as one event.
	pub fn push(&mut self, level: design::Level, text: impl Into<String>) {
		self.insert(level, text.into(), None);
	}

	/// [`Self::push`] with one trailing button. Pressing it dismisses the notice and makes
	/// [`Self::take_action`] return `true` on the host's next frame.
	pub fn push_action(
		&mut self,
		level: design::Level,
		text: impl Into<String>,
		action: impl Into<String>,
	) {
		self.insert(level, text.into(), Some(action.into()));
	}

	/// Whether the action button of any notice was pressed since the last call.
	pub fn take_action(&mut self) -> bool {
		std::mem::take(&mut self.action_clicked)
	}

	fn insert(&mut self, level: design::Level, text: String, action: Option<String>) {
		if let Some(shown) = self
			.items
			.iter_mut()
			.find(|toast| toast.level == level && toast.text == text)
		{
			shown.deadline = None;
			shown.leaving = false;
			shown.action = action;
			return;
		}
		self.items.push(Toast {
			id: self.next_id,
			level,
			text,
			action,
			deadline: None,
			shown: None,
			leaving: false,
			hovered: false,
			height: 0.0,
			swipe: 0.0,
			dragging: false,
			swipe_release: None,
		});
		self.next_id += 1;
		if self.items.len() > MAX {
			self.items.remove(0);
		}
	}
	/// Draws the live toasts stacked under the window chrome. `top` is the inset that
	/// clears whatever the caller draws above them.
	pub fn show(&mut self, ctx: &egui::Context, top: f32) {
		if self.items.is_empty() {
			return;
		}
		let now = ctx.input(|input| input.time);
		let colors = design::palette_for(ctx);
		let shadow = ctx.style_of(ctx.theme()).visuals.window_shadow;
		// Badge, close button and padding take about 80 points beside the text.
		let text_width = TEXT_WIDTH.min(ctx.content_rect().width() - 96.0).max(120.0);
		let mut appearing = false;
		let still = !crate::motion::on(ctx, crate::motion::Fx::Popups);
		let count = self.items.len();
		// The pointer resting anywhere on the deck fans the whole stack open, so every
		// notice can be read and dismissed. The deck's own bounds are remembered so the
		// gaps between open cards keep it open too.
		let deck_key = egui::Id::unique("toast-deck");
		let hovering_deck = ctx
			.data(|data| data.get_temp::<(egui::Rect, f64)>(deck_key))
			.is_some_and(|(rect, at)| {
				now - at < 0.15
					&& ctx
						.pointer_hover_pos()
						.is_some_and(|pos| rect.expand(6.0).contains(pos))
			});
		// Hovering opens the deck even with motion off: a still popup must not hide older
		// notices behind the front card.
		let expanded = self
			.items
			.iter()
			.any(|toast| toast.hovered || toast.dragging || toast.swipe_release.is_some())
			|| hovering_deck;
		// Remaining lifetimes drive both the countdown strip and the exit fade.
		let mut remaining = Vec::with_capacity(count);
		for toast in &mut self.items {
			let deadline = *toast.deadline.get_or_insert(now + lifetime(toast.level));
			remaining.push(deadline - now);
		}
		let fading = |remaining: f64| (remaining / FADE).clamp(0.0, 1.0) as f32;
		// Expanded layout: newest at the top, each older card in the slot after it. Exiting
		// cards give their space back as they fade, so the stack closes without a jump.
		let mut expanded_y = vec![top; count];
		if expanded {
			let mut cursor = top;
			for depth in 0..count {
				let index = count - 1 - depth;
				expanded_y[index] = cursor;
				let share = self.items[index].height.max(30.0) + GAP;
				cursor += share * fading(remaining[index]).max(0.0);
			}
		}
		let mut deck: Option<egui::Rect> = None;
		for (index, toast) in self.items.iter_mut().enumerate() {
			let left = remaining[index];
			if left <= 0.0 {
				continue;
			}
			// The newest card owns the front of the deck; older ones tuck behind it.
			let depth = (count - 1 - index) as f32;
			let target_y = if expanded {
				expanded_y[index]
			} else {
				top + depth.min(3.0) * OVERLAP
			};
			let y = crate::ui_fx::spring(
				ctx,
				crate::motion::Fx::Popups,
				egui::Id::unique(("toast-y", toast.id)),
				target_y,
				0.30,
			);
			let tucked = crate::ui_fx::spring(
				ctx,
				crate::motion::Fx::Popups,
				egui::Id::unique(("toast-depth", toast.id)),
				if expanded { 0.0 } else { depth },
				0.30,
			)
			.clamp(0.0, 3.0);
			let pose = crate::ui_fx::stack_pose(tucked, OVERLAP, SHRINK);
			let appear = if still {
				1.0
			} else {
				let dur = f64::from(crate::motion::duration(
					ctx,
					crate::motion::Fx::Popups,
					APPEAR as f32,
				));
				if dur <= 0.0 {
					1.0
				} else {
					((now - *toast.shown.get_or_insert(now)) / dur).clamp(0.0, 1.0)
				}
			};
			appearing |= appear < 1.0;
			// Ease out: quick start, soft landing.
			let appear = 1.0 - (1.0 - appear as f32).powi(3);
			// A crisp spring pop: the card grows the last few percent and brightens in.
			let pop = if still {
				crate::ui_fx::PopIn::SETTLED
			} else {
				crate::ui_fx::pop_in(
					ctx,
					crate::motion::Fx::Popups,
					egui::Id::unique(("toast-pop", toast.id)),
					0.96,
					0.0,
				)
			};
			// A released swipe eases back; a dismissed one keeps its distance and leaves.
			let swipe_x = if toast.dragging {
				toast.swipe
			} else if let Some((from, start)) = toast.swipe_release {
				let dur = f64::from(crate::motion::duration(
					ctx,
					crate::motion::Fx::Popups,
					0.26,
				));
				if dur <= 0.0 {
					toast.swipe_release = None;
					0.0
				} else {
					let t = crate::motion::expo_out(((now - start) / dur).clamp(0.0, 1.0) as f32);
					if t >= 1.0 {
						toast.swipe_release = None;
						0.0
					} else {
						appearing = true;
						from * (1.0 - t)
					}
				}
			} else {
				toast.swipe
			};
			let swiped = crate::ui_fx::swipe_pose(swipe_x, text_width + 40.0);
			// Out: drift away as the fade runs, and give the slot back as it goes.
			let out = fading(left);
			let exit = if still {
				0.0
			} else {
				EXIT * (1.0 - out).powi(2)
			};
			let (tint, icon) = match toast.level {
				design::Level::Info => (colors.accent, icons::Icon::Bell),
				design::Level::Success => (colors.positive, icons::Icon::Check),
				design::Level::Warning => (colors.warning, icons::Icon::ShieldWarning),
				design::Level::Error => (colors.danger, icons::Icon::ShieldWarning),
			};
			let mut dismissed = false;
			let mut action_clicked = false;
			let response = egui::Area::new(egui::Id::unique(("toast", toast.id)))
				.anchor(
					Align2::CENTER_TOP,
					egui::vec2(exit + swipe_x, y - SLIDE * (1.0 - appear)),
				)
				.order(egui::Order::Foreground)
				.sense(egui::Sense::click_and_drag())
				.show(ctx, |ui| {
					let mark = crate::motion::paint_mark(ui);
					ui.set_opacity(out * appear * pop.opacity * swiped.opacity);
					// Severity lives in the badge alone; the card stays the same neutral
					// surface as every other popover, sized to what it says.
					let glass = design::liquid_glass();
					let dark = ui.visuals().dark_mode;
					egui::Frame::new()
						.fill(if glass {
							design::glass_overlay_fill(dark, colors.raised, 210, 226)
						} else {
							colors.raised.to_opaque()
						})
						.stroke(Stroke::new(
							1.0,
							if glass {
								design::glass_border(dark)
							} else {
								colors.border
							},
						))
						.corner_radius(RADIUS)
						.shadow(shadow)
						.inner_margin(egui::Margin {
							left: 10,
							right: 6,
							top: 8,
							bottom: 8,
						})
						.show(ui, |ui| {
							ui.horizontal(|ui| {
								ui.spacing_mut().item_spacing.x = 10.0;
								let (badge, _) = ui.allocate_exact_size(
									egui::Vec2::splat(BADGE),
									egui::Sense::hover(),
								);
								ui.painter().circle_filled(
									badge.center(),
									BADGE / 2.0,
									tint.gamma_multiply(0.16),
								);
								icons::paint(ui.painter(), icon, badge.shrink(5.5), tint);
								let text = ui.painter().layout(
									toast.text.clone(),
									egui::FontId::proportional(13.5),
									colors.text_strong,
									text_width,
								);
								ui.add(egui::Label::new(text).selectable(false));
								ui.spacing_mut().item_spacing.x = 4.0;
								if let Some(action) = &toast.action {
									action_clicked |=
										design::button(ui, action, design::ButtonKind::Neutral)
											.clicked();
								}
								dismissed |= icons::button(
									ui,
									icons::Icon::Close,
									18.0,
									&crate::i18n::translate("toasts-show-dismiss"),
								)
								.clicked();
							});
						});
					crate::ui_fx::paint_pop(ui, mark, ui.min_rect().center(), pop);
					crate::motion::scale_since(ui, mark, ui.min_rect().center(), pose.scale);
				})
				.response;
			toast.height = response.rect.height();
			deck = Some(deck.map_or(response.rect, |deck| deck.union(response.rect)));
			// A drag carries the card with the pointer; a tap or a long enough swipe
			// dismisses it with the same fade as the deadline.
			if response.dragged() {
				toast.swipe += response.drag_delta().x;
				toast.dragging = true;
				toast.swipe_release = None;
				ctx.request_repaint();
			} else {
				toast.dragging = false;
			}
			if response.drag_stopped() {
				if toast.swipe.abs() >= SWIPE_DISMISS {
					dismissed = true;
				} else if toast.swipe != 0.0 {
					toast.swipe_release = Some((toast.swipe, now));
					toast.swipe = 0.0;
					ctx.request_repaint();
				}
			}
			if action_clicked {
				self.action_clicked = true;
				dismissed = true;
			} else if response.clicked() {
				dismissed = true;
			}
			// A slim countdown strip along the bottom edge, draining as the deadline nears.
			let fraction = crate::ui_fx::countdown(left, lifetime(toast.level));
			if fraction > 0.0 && !still {
				let bar = egui::Rect::from_min_max(
					egui::pos2(response.rect.left() + 7.0, response.rect.bottom() - 2.5),
					egui::pos2(response.rect.right() - 7.0, response.rect.bottom() - 0.5),
				);
				crate::ui_fx::progress_strip(
					&ctx.layer_painter(response.layer_id),
					bar,
					fraction,
					tint.gamma_multiply(0.8),
				);
			}
			// Reading is not a race: rest the pointer anywhere on the open deck and it waits.
			if dismissed {
				toast.leaving = true;
				toast.deadline = Some(now + if still { 0.0 } else { FADE });
			} else if (response.contains_pointer() || expanded) && !toast.leaving {
				toast.deadline = Some(now + lifetime(toast.level));
			}
			toast.hovered = response.contains_pointer() && !toast.leaving;
		}
		self.items
			.retain(|toast| toast.deadline.is_none_or(|deadline| deadline > now));
		if let Some(deck) = deck {
			ctx.data_mut(|data| data.insert_temp(deck_key, (deck, now)));
		}
		// A resting toast is a still image, so sleep until the soonest fade begins and
		// only then drive frames; repainting for the whole lifetime burns a CPU core to
		// redraw the same pixels. Hovering pushes its deadline out and reschedules here.
		let fade_in = self
			.items
			.iter()
			.filter_map(|toast| toast.deadline)
			.map(|deadline| deadline - FADE - now)
			.fold(f64::INFINITY, f64::min);
		if appearing || fade_in <= 0.0 {
			ctx.request_repaint();
		} else if fade_in.is_finite() {
			// While a countdown strip is visibly draining, drive it at a modest 25 fps rather
			// than a full refresh rate. An open deck has paused every deadline, so it costs
			// no frames at all until the pointer leaves or the fade begins.
			let delay = if still || expanded {
				std::time::Duration::from_secs_f64(fade_in)
			} else {
				std::time::Duration::from_secs_f64(fade_in)
					.min(std::time::Duration::from_millis(40))
			};
			ctx.request_repaint_after(delay);
		}
	}
}
