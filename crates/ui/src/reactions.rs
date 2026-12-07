use model::{Reaction, ReactionEmoji};

#[derive(Debug, PartialEq)]
pub enum Action {
	Reload,
	Toggle(ReactionEmoji),
	Inspect(ReactionEmoji, bool),
	Add(egui::Rect, egui::Id),
}

const PILL_HEIGHT: f32 = 27.0;
const PILL_RADIUS: f32 = PILL_HEIGHT * 0.5;
const PILL_PAD_X: f32 = 9.0;
const PILL_EMOJI: f32 = 18.0;
const PILL_GAP: f32 = 5.0;
const ADD_PILL_WIDTH: f32 = 28.0;

/// Stable key for a message's reaction chip, shared between `reactions::show` and flying sprites.
pub fn chip_id(message: model::Id, emoji: &ReactionEmoji) -> egui::Id {
	egui::Id::unique(("reaction-chip", message, emoji.id, emoji.name.clone()))
}

/// Stable key for where a newly added reaction chip will appear in `message`'s reaction strip.
pub fn row_slot_id(message: model::Id) -> egui::Id {
	egui::Id::unique(("reaction-row-slot", message))
}

/// Stable viewport key reported by the timeline scroll area for off-screen fly fade-out.
pub fn timeline_viewport_id() -> egui::Id {
	egui::Id::unique("timeline-reactions-viewport")
}

/// Launches a foreground flying-emoji sprite from `from` toward `message`'s reaction chip
/// (or its reaction-row insertion slot if the chip does not exist yet; or the nearest timeline
/// edge with fade-out if scrolled off-screen).
pub fn spawn_fly(
	ctx: &egui::Context,
	message: model::Id,
	emoji: &ReactionEmoji,
	from: egui::Rect,
	default_to: egui::Rect,
	sprite: crate::motion::FlySprite,
	accent: egui::Color32,
) {
	crate::motion::spawn_fly(
		ctx,
		crate::motion::FlySpec {
			fx: crate::motion::Fx::Reactions,
			target: chip_id(message, emoji),
			fallback_target: Some(row_slot_id(message)),
			viewport: Some(timeline_viewport_id()),
			from,
			default_to,
			sprite,
			burst_color: accent,
			duration: 0.38,
			peak_scale: 1.35,
			max_tilt: 0.24,
			burst_on_impact: true,
		},
	);
}

#[derive(Clone)]
struct RenderedChip {
	emoji: ReactionEmoji,
	spec: crate::motion::ExitPillSpec,
}

#[derive(Clone, Default)]
struct PreviousChips {
	frame: u64,
	chips: Vec<RenderedChip>,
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

fn reconcile_removed_chips(ctx: &egui::Context, message: model::Id, current: Vec<RenderedChip>) {
	let key = egui::Id::unique(("reactions-prev-chips", message));
	if !crate::motion::on(ctx, crate::motion::Fx::Reactions) {
		ctx.data_mut(|data| data.remove::<PreviousChips>(key));
		return;
	}
	let frame = ctx.cumulative_frame_nr();
	let removed: Vec<crate::motion::ExitPillSpec> = ctx.data_mut(|data| {
		let prev = data.get_temp_mut_or_default::<PreviousChips>(key);
		let mut exits = Vec::new();
		// Only animate removals from consecutive visible frames so scrolling a message into
		// view never spawns stale ghosts.
		if prev.frame > 0 && frame.saturating_sub(prev.frame) <= 2 {
			for old in &prev.chips {
				if !current.iter().any(|now| now.emoji.same(&old.emoji)) {
					exits.push(old.spec.clone());
				}
			}
		}
		prev.frame = frame;
		prev.chips = current;
		exits
	});
	for spec in removed {
		crate::motion::spawn_exit_pill(ctx, spec);
	}
}

fn reacting_names<'a>(names: impl Iterator<Item = &'a str>, count: u32) -> String {
	let names = names.take(3).collect::<Vec<_>>();
	let remaining = count.saturating_sub(names.len() as u32);
	let names = names.join(", ");
	if remaining == 0 {
		names
	} else {
		crate::i18n::translate_args(
			if remaining == 1 {
				"reactions-tooltip-one-other"
			} else {
				"reactions-tooltip-many-others"
			},
			&[("names", &names), ("count", &remaining.to_string())],
		)
	}
}

/// Reaction summaries name default emoji by their Discord shortcode, as custom emoji are.
fn summary_name(emoji: &ReactionEmoji) -> String {
	match (emoji.id, emoji.name.as_deref()) {
		(None, Some(name)) => crate::emoji_details::shortcode(name),
		_ => emoji.label(),
	}
}

fn reaction_button(
	ctx: &egui::Context,
	avatars: &mut crate::avatars::Avatars,
	emoji: &ReactionEmoji,
	count: u32,
	demo: bool,
	hide_count: bool,
) -> egui::Button<'static> {
	let label = emoji.label();
	let mut count = egui::RichText::new(count.to_string());
	// While the count rolls, the chip keeps its width and the roll paints the digits.
	if hide_count {
		count = count.color(egui::Color32::TRANSPARENT);
	}
	match emoji.id {
		None => match crate::emoji::image(ctx, &label, 18.0) {
			Some(image) => {
				egui::Button::image_and_text(image, count).image_tint_follows_text_color(false)
			}
			None => crate::emoji::button(ctx, &label, count.text().to_owned()),
		},
		Some(id) => {
			let image = avatars
				.custom_image(ctx, id, 18.0, demo)
				.unwrap_or_else(|| crate::emoji::blank(ctx, 18.0));
			egui::Button::image_and_text(image.alt_text(label), count)
				.image_tint_follows_text_color(false)
		}
	}
}

/// Height of the pill strip, using the same row size as [`show`].
/// Empty and still-loading counts reserve nothing.
pub fn estimated_height(ui: &egui::Ui, reactions: Option<&[Reaction]>, width: f32) -> f32 {
	let Some(reactions) = reactions.filter(|reactions| !reactions.is_empty()) else {
		return 0.0;
	};
	let width = width.max(40.0);
	let font = egui::TextStyle::Button.resolve(ui.style());
	let mut rows = 1u32;
	let mut used = 0.0_f32;
	let mut push_pill = |pill: f32| {
		if used > 0.0 && used + 5.0 + pill > width {
			rows += 1;
			used = pill;
		} else {
			used = if used == 0.0 { pill } else { used + 5.0 + pill };
		}
	};
	for reaction in reactions {
		let text_width = ui
			.painter()
			.layout_no_wrap(
				reaction.count.to_string(),
				font.clone(),
				egui::Color32::WHITE,
			)
			.size()
			.x;
		push_pill(PILL_PAD_X * 2.0 + PILL_EMOJI + PILL_GAP + text_width);
	}
	push_pill(ADD_PILL_WIDTH);
	6.0 + rows as f32 * (PILL_HEIGHT + 5.0)
}

#[allow(clippy::too_many_arguments)]
pub fn show(
	ui: &mut egui::Ui,
	reactions: Option<&[Reaction]>,
	enabled: bool,
	writing: bool,
	refreshing: bool,
	media: (&mut crate::avatars::Avatars, bool),
	message: model::Id,
	details: Option<&client_core::reactions::ReactionUsers>,
	can_react: impl Fn(&ReactionEmoji, bool) -> bool,
) -> Option<Action> {
	// Unknown cached counts are not a failure while history/reactions are loading.
	// Allocate no placeholder row, so reaction-free messages do not jump in height.
	if reactions.is_some_and(<[Reaction]>::is_empty) {
		let slot = egui::Rect::from_min_size(
			egui::pos2(ui.cursor().left() + PILL_PAD_X, ui.cursor().top() + 5.0),
			egui::Vec2::splat(PILL_EMOJI),
		);
		crate::motion::report_target(
			ui.ctx(),
			crate::motion::Fx::Reactions,
			row_slot_id(message),
			slot,
		);
		reconcile_removed_chips(ui.ctx(), message, Vec::new());
		return None;
	}
	if reactions.is_none() && refreshing {
		return None;
	}
	let mut action = None;
	let mut rendered_chips = Vec::new();
	ui.horizontal_wrapped(|ui| {
		ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
		ui.spacing_mut().button_padding = egui::vec2(6.0, 3.0);
		ui.spacing_mut().interact_size.y = PILL_HEIGHT;
		let Some(reactions) = reactions else {
			ui.weak(crate::i18n::translate(
				"reactions-show-reactions-unavailable",
			));
			if ui
				.add_enabled(
					enabled,
					egui::Button::new(crate::i18n::translate("reactions-show-reload-reactions"))
						.small(),
				)
				.clicked()
			{
				action = Some(Action::Reload);
			}
			return;
		};
		if writing || refreshing {
			ui.visuals_mut().disabled_alpha = 1.0;
		}
		let copy_markup =
			crate::interface_tweaks::on(ui.ctx(), extensions::InterfaceTweak::CopyEmojiMarkup);
		// Chips that appear on a message already on screen pop in; the first render does not.
		let seen = egui::Id::unique(("reactions-seen", message));
		let message_seen = ui.ctx().data(|data| data.get_temp::<bool>(seen).is_some());
		ui.ctx().data_mut(|data| data.insert_temp(seen, true));
		let colors = crate::design::palette(ui);
		let font = egui::FontId::new(13.0, crate::design::semibold_family(ui.ctx()));
		let mut any_interactive = false;
		for reaction in reactions {
			let label = format!("{} {}", reaction.emoji.label(), reaction.count);
			let chip = chip_id(message, &reaction.emoji);
			let in_flight = crate::motion::is_fly_in_flight(ui.ctx(), chip);
			let impacts = crate::motion::impact_count(ui.ctx(), chip);
			let (display_count, rolling) = crate::motion::roll_held(
				ui.ctx(),
				crate::motion::Fx::Reactions,
				chip,
				u64::from(reaction.count),
				in_flight,
			);
			let width_count = rolling
				.map_or(display_count, |(prev, _)| prev.max(display_count))
				.max(u64::from(reaction.count));
			let count_width = ui
				.painter()
				.layout_no_wrap(width_count.to_string(), font.clone(), colors.text)
				.size()
				.x;
			let pill_width = PILL_PAD_X * 2.0 + PILL_EMOJI + PILL_GAP + count_width;
			let interactive = !writing
				&& !refreshing
				&& reaction.emoji.name.is_some()
				&& can_react(&reaction.emoji, !reaction.me);
			any_interactive |= interactive;
			let (rect, mut response) = ui.allocate_exact_size(
				egui::vec2(pill_width, PILL_HEIGHT),
				if interactive {
					egui::Sense::click()
				} else {
					egui::Sense::hover()
				},
			);
			if interactive {
				response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
			}
			response.widget_info(|| {
				egui::WidgetInfo::selected(egui::Role::Button, interactive, reaction.me, &label)
			});

			let emoji_rect = egui::Rect::from_center_size(
				egui::pos2(rect.left() + PILL_PAD_X + PILL_EMOJI * 0.5, rect.center().y),
				egui::Vec2::splat(PILL_EMOJI),
			);
			crate::motion::report_target(ui.ctx(), crate::motion::Fx::Reactions, chip, emoji_rect);

			let hot = interactive && (response.hovered() || response.has_focus());
			let hover_t = crate::motion::spring(
				ui.ctx(),
				crate::motion::Fx::Reactions,
				chip.with("hover"),
				if hot { 1.0 } else { 0.0 },
				0.24,
			);
			let press = if interactive {
				crate::motion::press(ui, crate::motion::Fx::Reactions, &response)
			} else {
				0.0
			};
			let visually_active = reaction.me && !in_flight;
			let active_t = crate::motion::state(
				ui,
				crate::motion::Fx::Reactions,
				chip.with("active"),
				visually_active,
				1.4,
			);

			// Impact spring pop (`1.0 -> 1.24 -> 1.0`) when a flying emoji lands or when the
			// user directly toggles this reaction on.
			let direct_on = u64::from(visually_active);
			let pop_trigger = impacts.wrapping_mul(31).wrapping_add(if visually_active {
				u64::from(reaction.count) << 1 | 1
			} else {
				0
			});
			let pop_scale = if visually_active || impacts > 0 {
				crate::motion::pop_peak(
					ui.ctx(),
					crate::motion::Fx::Reactions,
					chip,
					pop_trigger,
					1.24,
				)
			} else {
				// Keep pop key synced when un-reacting so a subsequent toggle re-triggers.
				let _ = crate::motion::pop_peak(
					ui.ctx(),
					crate::motion::Fx::Reactions,
					chip,
					pop_trigger,
					1.0,
				);
				1.0
			};

			// Direct chip click turning `me` ON (without a flying sprite) triggers a foreground
			// radial spark burst around the pill.
			let burst_key = chip.with("direct-burst-me");
			let prev_me = ui.ctx().data_mut(|data| {
				let prev = data.get_temp::<(u64, u64)>(burst_key);
				data.insert_temp(burst_key, (direct_on, impacts));
				prev
			});
			if message_seen
				&& let Some((was_on, prev_impacts)) = prev_me
				&& was_on == 0
				&& direct_on == 1
				&& prev_impacts == impacts
			{
				crate::motion::spawn_burst(
					ui.ctx(),
					crate::motion::BurstSpec {
						fx: crate::motion::Fx::Reactions,
						center: rect.center(),
						radius: rect.height() * 0.56,
						color: colors.accent,
						duration: 0.44,
					},
				);
			}

			// Kuratlielia-style pill visuals: soft capsule, hover lift/tint, glowing active ring.
			let idle_fill = blend_color(colors.raised, colors.hover, hover_t * 0.75);
			let active_fill = blend_color(colors.raised, colors.accent, 0.18 + 0.07 * hover_t);
			let fill = blend_color(idle_fill, active_fill, active_t);
			let idle_border = blend_color(colors.border, colors.text_strong, hover_t * 0.22);
			let active_border = colors.accent.gamma_multiply(0.74 + 0.22 * hover_t);
			let border = blend_color(idle_border, active_border, active_t);
			let stroke = egui::Stroke::new(1.0 + 0.35 * active_t, border);
			let text_color = blend_color(
				blend_color(colors.text, colors.text_strong, hover_t * 0.6),
				blend_color(colors.accent, colors.text_strong, 0.35),
				active_t,
			);

			let landing_pad = in_flight && display_count == 0;
			let alpha = if landing_pad { 0.28 } else { 1.0 };

			let mark = crate::motion::paint_mark(ui);
			if active_t > 0.02 {
				ui.painter().rect_stroke(
					rect.expand(1.5),
					PILL_RADIUS + 1.5,
					egui::Stroke::new(2.4, colors.accent.gamma_multiply(0.18 * active_t * alpha)),
					egui::StrokeKind::Outside,
				);
			}
			ui.painter().rect(
				rect,
				PILL_RADIUS,
				fill.gamma_multiply(alpha),
				egui::Stroke::new(stroke.width, stroke.color.gamma_multiply(alpha)),
				egui::StrokeKind::Inside,
			);

			let emoji_label = reaction.emoji.label();
			let emoji_image = match reaction.emoji.id {
				None => crate::emoji::image(ui.ctx(), &emoji_label, PILL_EMOJI),
				Some(id) => Some(
					media
						.0
						.custom_image(ui.ctx(), id, PILL_EMOJI, media.1)
						.unwrap_or_else(|| crate::emoji::blank(ui.ctx(), PILL_EMOJI)),
				),
			};
			let exit_sprite =
				crate::motion::on(ui.ctx(), crate::motion::Fx::Reactions).then(|| {
					crate::motion::FlySprite::from_image(
						ui.ctx(),
						emoji_image.as_ref(),
						&emoji_label,
						colors.text_strong,
					)
				});
			if let Some(image) = emoji_image {
				let image = if alpha < 1.0 {
					image.tint(egui::Color32::WHITE.gamma_multiply(alpha))
				} else {
					image
				};
				image.paint_at(ui, emoji_rect);
			} else {
				ui.painter().text(
					emoji_rect.center(),
					egui::Align2::CENTER_CENTER,
					&emoji_label,
					egui::FontId::proportional(14.5),
					colors.text_strong.gamma_multiply(alpha),
				);
			}

			let count_rect = egui::Rect::from_min_max(
				egui::pos2(rect.right() - PILL_PAD_X - count_width, rect.top()),
				egui::pos2(rect.right() - PILL_PAD_X, rect.bottom()),
			);
			if let Some((previous, t)) = rolling {
				crate::motion::paint_roll(
					ui.painter(),
					count_rect,
					(previous, display_count),
					t,
					font.clone(),
					text_color.gamma_multiply(alpha),
				);
			} else if !landing_pad {
				let galley = ui.painter().layout_no_wrap(
					display_count.to_string(),
					font.clone(),
					text_color.gamma_multiply(alpha),
				);
				let pos = egui::pos2(
					count_rect.right() - galley.size().x,
					count_rect.center().y - galley.size().y * 0.5,
				);
				ui.painter()
					.galley(pos, galley, text_color.gamma_multiply(alpha));
			}

			let hover_lift = -1.8 * hover_t * (1.0 - 0.7 * press);
			let total_scale = pop_scale * (1.0 + 0.055 * hover_t - 0.08 * press);
			crate::motion::slide(ui, mark, egui::vec2(0.0, hover_lift));
			crate::motion::scale_since(ui, mark, rect.center(), total_scale);

			if let Some(sprite) = exit_sprite {
				rendered_chips.push(RenderedChip {
					emoji: reaction.emoji.clone(),
					spec: crate::motion::ExitPillSpec {
						fx: crate::motion::Fx::Reactions,
						rect,
						corner_radius: PILL_RADIUS,
						fill,
						stroke,
						sprite,
						count_text: reaction.count.to_string(),
						text_color,
					},
				});
			}

			let matching = details
				.filter(|value| value.message == message && value.emoji.same(&reaction.emoji));
			if response.hovered() && matching.is_none() && action.is_none() {
				action = Some(Action::Inspect(reaction.emoji.clone(), false));
			}
			let clicked = interactive && response.clicked();
			let secondary_clicked = response.secondary_clicked();
			let width = 320.0_f32.min((ui.ctx().content_rect().width() - 40.0).max(180.0));
			egui::Popup::from_response(&response)
				.kind(egui::PopupKind::Tooltip)
				.open(interactive && egui::Tooltip::should_show_tooltip(&response, false))
				.gap(4.0)
				.width(width)
				.interactable(false)
				.frame(
					egui::Frame::popup(ui.style())
						.fill(if crate::design::liquid_glass() {
							crate::design::glass_overlay_fill(
								ui.visuals().dark_mode,
								colors.base,
								206,
								222,
							)
						} else {
							colors.base
						})
						.stroke(egui::Stroke::new(1.0, colors.border))
						.inner_margin(12)
						.corner_radius(6),
				)
				.show(|ui| {
					ui.set_width(width - 24.0);
					ui.horizontal_centered(|ui| {
						if let Some(image) = match reaction.emoji.id {
							Some(id) => Some(
								media
									.0
									.custom_image(ui.ctx(), id, 52.0, media.1)
									.unwrap_or_else(|| crate::emoji::blank(ui.ctx(), 52.0)),
							),
							// The full-size raster matches message artwork; the atlas cell bridges it.
							None => crate::emoji::lookup(&reaction.emoji.label())
								.and_then(|cell| media.0.unicode_image(ui.ctx(), cell, 52.0))
								.or_else(|| {
									crate::emoji::image(ui.ctx(), &reaction.emoji.label(), 52.0)
								}),
						} {
							ui.add(image);
						} else {
							ui.label(
								egui::RichText::new(reaction.emoji.label())
									.size(26.0)
									.color(colors.text_strong),
							);
						}
						ui.add_space(8.0);
						let summary = if let Some(value) = matching
							&& !value.users.is_empty()
						{
							let reactors = reacting_names(
								value.users.iter().map(|user| user.name.as_str()),
								reaction.count,
							);
							crate::i18n::translate_args(
								"reactions-tooltip-reacted-by",
								&[
									("emoji", &summary_name(&reaction.emoji)),
									("reactors", &reactors),
								],
							)
						} else if matching.is_some_and(|value| value.error.is_some()) {
							crate::i18n::translate("reactions-tooltip-unavailable")
						} else {
							crate::i18n::translate("reactions-show-users-loading-reactions")
						};
						ui.add(
							egui::Label::new(
								egui::RichText::new(summary).size(15.0).color(colors.text),
							)
							.wrap(),
						);
					});
				});
			if copy_markup {
				// The tweak turns right-click into a menu that keeps the reactor list one
				// choice away.
				egui::Popup::context_menu(&response).show(|ui| {
					if ui
						.button(crate::i18n::translate(
							"timeline-message-actions-view-reactions",
						))
						.clicked()
					{
						action = Some(Action::Inspect(reaction.emoji.clone(), true));
						ui.close();
					}
					if let Some(markup) = crate::emoji::reaction_markup(&reaction.emoji)
						&& ui
							.button(crate::i18n::translate("emoji-copy-markup"))
							.clicked()
					{
						ui.ctx().copy_text(markup);
						ui.close();
					}
				});
			} else if secondary_clicked {
				action = Some(Action::Inspect(reaction.emoji.clone(), true));
			}
			if clicked {
				action = Some(Action::Toggle(reaction.emoji.clone()));
			}
		}

		// Record the next-chip insertion slot (where a newly picked reaction pill will appear).
		let next_slot = egui::Rect::from_min_size(
			egui::pos2(ui.cursor().left() + PILL_PAD_X, ui.cursor().top() + 4.5),
			egui::Vec2::splat(PILL_EMOJI),
		);
		crate::motion::report_target(
			ui.ctx(),
			crate::motion::Fx::Reactions,
			row_slot_id(message),
			next_slot,
		);

		// Crisp Kuratlielia quick-add smiley pill.
		if enabled
			&& any_interactive
			&& !writing
			&& !refreshing
			&& reactions.len() < model::MAX_REACTIONS
		{
			let add_id = egui::Id::unique(("reaction-add-pill", message));
			let (add_rect, add_resp) = ui.allocate_exact_size(
				egui::vec2(ADD_PILL_WIDTH, PILL_HEIGHT),
				egui::Sense::click(),
			);
			let add_resp = add_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
			let add_hot = add_resp.hovered() || add_resp.has_focus();
			let add_hover = crate::motion::spring(
				ui.ctx(),
				crate::motion::Fx::Reactions,
				add_id.with("hover"),
				if add_hot { 1.0 } else { 0.0 },
				0.24,
			);
			let add_press = crate::motion::press(ui, crate::motion::Fx::Reactions, &add_resp);
			let add_mark = crate::motion::paint_mark(ui);
			let add_fill = blend_color(colors.raised.gamma_multiply(0.55), colors.hover, add_hover);
			let add_border =
				blend_color(colors.border, colors.accent.gamma_multiply(0.6), add_hover);
			ui.painter().rect(
				add_rect,
				PILL_RADIUS,
				add_fill,
				egui::Stroke::new(1.0, add_border),
				egui::StrokeKind::Inside,
			);
			let icon_color = blend_color(colors.muted, colors.text_strong, add_hover);
			crate::icons::paint(
				ui.painter(),
				crate::icons::Icon::Smile,
				egui::Rect::from_center_size(add_rect.center(), egui::Vec2::splat(13.5)),
				icon_color,
			);
			crate::motion::slide(
				ui,
				add_mark,
				egui::vec2(0.0, -1.6 * add_hover * (1.0 - 0.7 * add_press)),
			);
			crate::motion::scale_since(
				ui,
				add_mark,
				add_rect.center(),
				1.0 + 0.06 * add_hover - 0.08 * add_press,
			);
			let add_label = crate::i18n::translate("reactions-add-button-add-reaction");
			add_resp
				.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &add_label));
			let add_resp = crate::icons::immediate_tooltip(add_resp, &add_label);
			if add_resp.clicked() && action.is_none() {
				action = Some(Action::Add(add_rect, add_resp.id));
			}
		}
	});
	reconcile_removed_chips(ui.ctx(), message, rendered_chips);
	action
}

pub fn show_frozen(
	ui: &mut egui::Ui,
	reactions: Option<&[Reaction]>,
	media: (&mut crate::avatars::Avatars, bool),
) {
	if reactions.is_none_or(<[Reaction]>::is_empty) {
		return;
	}
	ui.horizontal_wrapped(|ui| {
		ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
		ui.spacing_mut().button_padding = egui::vec2(6.0, 3.0);
		ui.spacing_mut().interact_size.y = 26.0;
		ui.visuals_mut().disabled_alpha = 1.0;
		for reaction in reactions.unwrap_or_default() {
			let label = format!("{} {}", reaction.emoji.label(), reaction.count);
			let button = reaction_button(
				ui.ctx(),
				media.0,
				&reaction.emoji,
				reaction.count,
				media.1,
				false,
			);
			let response = ui.add_enabled(
				false,
				button
					.gap(PILL_GAP)
					.min_size(egui::vec2(0.0, PILL_HEIGHT))
					.corner_radius(PILL_RADIUS as u8)
					.selected(reaction.me),
			);
			response.widget_info(|| {
				egui::WidgetInfo::selected(egui::Role::Button, false, reaction.me, &label)
			});
		}
	});
}

pub fn add_button(
	ui: &mut egui::Ui,
	enabled: bool,
	writing: bool,
) -> Option<(egui::Rect, egui::Id)> {
	let response = ui
		.add_enabled_ui(enabled && !writing, |ui| {
			crate::icons::button_immediate(
				ui,
				crate::icons::Icon::Smile,
				28.0,
				&crate::i18n::translate("reactions-add-button-add-reaction"),
			)
		})
		.inner;
	response.clicked().then_some((response.rect, response.id))
}

/// Hover-bar reactions before the reader has used any emoji this session.
pub const QUICK_DEFAULTS: [&str; 3] = ["👍", "❤️", "😂"];

/// One quick reaction in the message hover bar, sized like its icon buttons.
pub fn quick_button(ui: &mut egui::Ui, emoji: &str, reacted: bool) -> egui::Response {
	let colors = crate::design::palette(ui);
	let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(28.0), egui::Sense::click());
	if reacted || response.hovered() || response.has_focus() {
		ui.painter().rect_filled(
			rect,
			6,
			if reacted {
				colors.selected
			} else {
				colors.hover
			},
		);
	}
	// Dock-style magnify: the hovered emoji springs up past its size and settles; a press
	// squeezes it.
	let hot = response.hovered() && ui.is_enabled();
	let grow = crate::motion::spring(
		ui.ctx(),
		crate::motion::Fx::Reactions,
		response.id.with("magnify"),
		if hot { 1.0 } else { 0.0 },
		0.3,
	);
	let press = crate::motion::press(ui, crate::motion::Fx::Reactions, &response);
	let base = 22.0 * (1.0 + 0.22 * grow) * (1.0 - 0.12 * press);
	let size = (base * crate::design::icon_scale()).min(28.0);
	let target = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(size));
	let tint = if ui.is_enabled() {
		egui::Color32::WHITE
	} else {
		egui::Color32::WHITE.gamma_multiply(0.4)
	};
	if let Some(image) = crate::emoji::image(ui.ctx(), emoji, size) {
		image.tint(tint).paint_at(ui, target);
	} else {
		ui.painter().text(
			rect.center(),
			egui::Align2::CENTER_CENTER,
			emoji,
			egui::FontId::proportional(16.0),
			colors.text_strong.gamma_multiply(tint.a() as f32 / 255.0),
		);
	}
	let label = crate::i18n::translate_args("reactions-quick-react", &[("emoji", emoji)]);
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), reacted, &label)
	});
	crate::icons::immediate_tooltip(response, &label)
}

/// Vertical space the who-reacted dialog keeps for its title, emoji tabs and footer.
const LIST_RESERVED: f32 = 190.0;

/// A who-reacted row: [`Avatars::show_plain`] at 36px and the name beside it.
///
/// [`Avatars::show_plain`]: crate::avatars::Avatars::show_plain
const REACTOR: crate::skeleton::Row = crate::skeleton::Row {
	height: 36.0,
	avatar: 36.0,
	square: false,
	lines: 1,
	inset: 0.0,
};

/// `count` reactor rows, spaced like the list.
fn pending_reactors(ui: &mut egui::Ui, count: usize) {
	let gap = ui.spacing().item_spacing.y;
	crate::skeleton::rows_spaced(
		ui,
		&crate::i18n::translate("reactions-show-users-loading-reactions"),
		REACTOR,
		count,
		gap,
	);
}

pub fn show_users(
	ctx: &egui::Context,
	state: &mut client_core::State,
	avatars: &mut crate::avatars::Avatars,
	commands: &mut Vec<client_core::Command>,
) -> Option<model::User> {
	let details = state
		.reactions
		.users
		.as_ref()
		.filter(|details| details.open)?;
	let reactions = state
		.timeline
		.get(details.message)
		.and_then(|message| message.reactions.clone())
		.unwrap_or_default();
	let mut select = None;
	let mut more = false;
	let mut close = false;
	let mut profile = None;
	let response = crate::dialog::Dialog::new(
		"reaction-users",
		crate::i18n::translate("reactions-show-users-reactions"),
	)
	.width(560.0)
	.show(ctx, |dialog| {
		dialog.content(|ui| {
			ui.horizontal_wrapped(|ui| {
				for reaction in &reactions {
					let selected = details.emoji.same(&reaction.emoji);
					if ui
						.add(
							reaction_button(
								ui.ctx(),
								avatars,
								&reaction.emoji,
								reaction.count,
								state.demo,
								false,
							)
							.selected(selected),
						)
						.clicked()
						&& !selected
					{
						select = Some(reaction.emoji.clone());
					}
				}
			});
		});
		// As many reactor rows as the reaction counts, up to what the list shows unscrolled.
		// Dialog content spaces its rows 8px apart.
		let pitch = REACTOR.height + 8.0;
		let fits = ((dialog.scroll_height(LIST_RESERVED) + 8.0) / pitch).floor();
		let first_page = reactions
			.iter()
			.find(|reaction| details.emoji.same(&reaction.emoji))
			.map_or(3, |reaction| reaction.count as usize)
			.clamp(1, fits.max(1.0) as usize);
		dialog.scroll(LIST_RESERVED, |ui| {
			if details.users.is_empty() && details.loading {
				pending_reactors(ui, first_page);
			} else if details.users.is_empty() {
				crate::dialog::hint(
					ui,
					details
						.error
						.unwrap_or("reactions-show-users-nobody-currently-has-this-reaction"),
				);
			}
			for user in &details.users {
				let row = ui
					.horizontal(|ui| {
						avatars.show_plain(ui, user, REACTOR.avatar, state.demo);
						ui.label(crate::design::medium(ui, &user.name, 15.0));
					})
					.response;
				// The avatar and name open the full profile, which takes this dialog's place.
				let person = ui
					.interact(
						row.rect,
						ui.make_persistent_id(("reactor", user.id)),
						egui::Sense::click(),
					)
					.on_hover_cursor(egui::CursorIcon::PointingHand);
				person.widget_info(|| {
					egui::WidgetInfo::labeled(egui::Role::Button, true, &user.name)
				});
				if person.clicked() && !user.webhook {
					profile = Some(user.clone());
				}
			}
			if details.users.len() >= client_core::reactions::MAX_REACTION_USERS {
				crate::dialog::hint(ui, "reactions-show-users-showing-the-first-1-000-reactions");
			} else if let Some(error) = details.error {
				crate::dialog::notice(ui, crate::dialog::Level::Warning, error);
				if crate::dialog::action(
					ui,
					"reactions-show-users-retry",
					crate::dialog::Action::Neutral,
				)
				.clicked()
				{
					more = true;
				}
			} else if !details.exhausted {
				if details.loading {
					// A first page shows its placeholder rows above instead.
					if !details.users.is_empty() {
						pending_reactors(ui, 2);
					}
				} else if crate::dialog::action(
					ui,
					"reactions-show-users-load-more",
					crate::dialog::Action::Neutral,
				)
				.clicked()
				{
					more = true;
				}
			}
		});
		dialog.footer(|ui| {
			close = crate::dialog::action(
				ui,
				"reactions-show-users-close",
				crate::dialog::Action::Primary,
			)
			.clicked();
		});
	});
	close |= response.close || profile.is_some();
	if close {
		state.close_reaction_users();
	} else if let Some(emoji) = select {
		if let Some(command) = state.request_reaction_users(details.message, emoji, true) {
			commands.push(command);
		}
	} else if more && let Some(command) = state.next_reaction_users_page() {
		commands.push(command);
	}
	profile
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn keyboard_reaction_toggle_and_disabled_refresh_emit_only_local_actions() {
		let values = vec![Reaction {
			emoji: ReactionEmoji {
				id: None,
				name: Some("👍".into()),
			},
			count: 3,
			me: true,
			me_burst: false,
		}];
		for (enabled, toggle) in [(true, true), (false, true), (true, false), (false, false)] {
			let ctx = egui::Context::default();
			crate::emoji::install(&ctx).unwrap();
			let mut action = None;
			for key in [None, Some(egui::Key::Tab), Some(egui::Key::Enter)] {
				let input = egui::RawInput {
					screen_rect: Some(egui::Rect::from_min_size(
						egui::Pos2::ZERO,
						egui::vec2(240.0, 180.0),
					)),
					events: key
						.map(|key| {
							vec![egui::Event::Key {
								key,
								physical_key: None,
								pressed: true,
								repeat: false,
								modifiers: egui::Modifiers::NONE,
							}]
						})
						.unwrap_or_default(),
					..Default::default()
				};
				let mut output = ctx.run_ui(input, |ui| {
					action = show(
						ui,
						Some(&values),
						enabled,
						false,
						false,
						(&mut crate::avatars::Avatars::default(), true),
						model::Id(1),
						None,
						|_, add| {
							assert!(!add, "The owned reaction is removed");
							toggle
						},
					);
				});
				assert!(output.platform_output.commands.is_empty());
				output.textures_delta.clear();
			}
			assert!(
				matches!(action, Some(Action::Toggle(ref emoji)) if toggle && emoji.same(&values[0].emoji))
					|| (!toggle && action.is_none())
			);
		}
	}
}
