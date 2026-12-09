//! Incoming typing uses existing conversation identities, never profile or directory requests.
use client_core::State;
use model::Id;
use std::time::Instant;

/// The name this conversation shows for a typist: a loaded guild nickname still wins, and the
/// identities the channel and its messages already carry are shown under the local friend
/// nickname, so the indicator names a DM the way its title and message authors do.
fn name(state: &State, channel: Id, user: Id) -> Option<&str> {
	state
		.channels
		.iter()
		.find(|entry| entry.id == channel)
		.and_then(|entry| entry.recipients.iter().find(|entry| entry.id == user))
		.map(|recipient| state.user_display_name(recipient))
		.or_else(|| {
			state
				.members
				.as_ref()
				.filter(|members| members.channel == channel)
				.and_then(|members| {
					members
						.slots
						.iter()
						.flatten()
						.filter_map(|slot| match slot {
							model::MemberSlot::Person(m) => Some(m),
							_ => None,
						})
						.find(|member| member.user.id == user)
				})
				.map(|member| {
					member
						.nick
						.as_deref()
						.filter(|nick| !nick.is_empty())
						.unwrap_or_else(|| state.user_display_name(&member.user))
				})
		})
		.or_else(|| {
			// A message this person wrote names them the way their author label does, so it wins
			// over a mention of them, which only carries the display name.
			let matching = || {
				state
					.timeline
					.iter()
					.filter(|message| message.channel == channel)
			};
			matching()
				.find(|message| message.author.id == user)
				.map(|message| state.message_author_name(message))
				.or_else(|| {
					matching().find_map(|message| {
						message
							.mentions
							.iter()
							.find(|entry| entry.id == user)
							.map(|user| state.user_display_name(user))
					})
				})
		})
}

/// The person behind a typing id, from the identities this conversation already carries: a
/// loaded guild member first, then a message they wrote or were mentioned in.
fn typist(state: &State, channel: Id, user: Id) -> Option<&model::User> {
	state
		.channels
		.iter()
		.find(|entry| entry.id == channel)
		.and_then(|entry| entry.recipients.iter().find(|entry| entry.id == user))
		.or_else(|| {
			state
				.members
				.as_ref()
				.filter(|members| members.channel == channel)
				.and_then(|members| {
					members.slots.iter().flatten().find_map(|slot| match slot {
						model::MemberSlot::Person(member) if member.user.id == user => {
							Some(&member.user)
						}
						_ => None,
					})
				})
		})
		.or_else(|| {
			let matching = || {
				state
					.timeline
					.iter()
					.filter(|message| message.channel == channel)
			};
			matching()
				.find(|message| message.author.id == user)
				.map(|message| &message.author)
				.or_else(|| {
					matching()
						.find_map(|message| message.mentions.iter().find(|entry| entry.id == user))
				})
		})
}

/// Text runs for the indicator; `Some(user)` marks a typist name, rendered in the strong weight.
fn segments(state: &State, channel: Id, now: Instant) -> Option<Vec<(String, Option<Id>)>> {
	if state.selected != Some(channel) {
		return None;
	}
	let mut names = Vec::new();
	let mut count = 0;
	for user in state.typing_users(now) {
		count += 1;
		if names.len() < 3
			&& let Some(name) = name(state, channel, user)
		{
			let name: String = name
				.chars()
				.take(40)
				.map(|c| if c.is_control() { ' ' } else { c })
				.collect();
			if !name.trim().is_empty() {
				names.push((name, user));
			}
		}
	}
	if count == 0 {
		return None;
	}
	let verb = if count == 1 {
		" is typing…"
	} else {
		" are typing…"
	};
	if names.is_empty() {
		return Some(vec![(
			if count == 1 {
				"Someone is typing…".into()
			} else {
				format!("{count} people are typing…")
			},
			None,
		)]);
	}
	let others = count - names.len();
	let mut out: Vec<(String, Option<Id>)> = Vec::with_capacity(names.len() * 2 + 2);
	let last_index = names.len() - 1 + usize::from(others > 0);
	for (index, (name, user)) in names.into_iter().enumerate() {
		if index > 0 {
			out.push((
				if index == last_index { " and " } else { ", " }.into(),
				None,
			));
		}
		out.push((name, Some(user)));
	}
	if others > 0 {
		out.push((
			format!(" and {others} other{}", if others == 1 { "" } else { "s" }),
			None,
		));
	}
	out.push((verb.into(), None));
	Some(out)
}

#[cfg(test)]
fn label(state: &State, channel: Id, now: Instant) -> Option<String> {
	segments(state, channel, now).map(|parts| parts.into_iter().map(|(text, _)| text).collect())
}

/// Height the timeline reserves for the indicator above the composer. The conversation keeps
/// the gap on idle frames, so typing never moves messages.
pub(super) const OVERLAY_HEIGHT: f32 = 22.0;
/// The built-in plugin that puts a picture and a profile card on each typist.
const TYPING_TWEAKS: &str = "typing-tweaks";
const TEXT_SIZE: f32 = 12.5;
const DOT_RADIUS: f32 = 2.5;
const DOT_STEP: f32 = 7.0;
const DOT_PERIOD: f64 = 1.2;
/// Small enough to sit inside the strip beside the dots and the names.
const AVATAR_SIZE: f32 = 14.0;
const AVATAR_GAP: f32 = 4.0;

/// Whether the indicator has anything to say for this conversation right now.
pub(super) fn active(state: &State, channel: Id, now: Instant) -> bool {
	segments(state, channel, now).is_some()
}

/// What the timeline can lend the indicator beside the line itself: the avatar cache the
/// typists' pictures come from, and the profile card a clicked name opens.
pub(super) struct Extras<'a> {
	pub avatars: &'a mut crate::avatars::Avatars,
	pub profile: &'a mut crate::profiles::ProfileSession,
}

/// Paints the indicator, with the TypingTweaks plugin's avatars and clickable names when the
/// caller has an [`Extras`] to lend.
pub(super) fn overlay_with(
	ui: &mut egui::Ui,
	rect: egui::Rect,
	state: &State,
	channel: Id,
	now: Instant,
	background: egui::Color32,
	mut extras: Option<Extras<'_>>,
) {
	let colors = crate::design::palette(ui);
	// The line slides up as someone starts typing and fades out with its last words when
	// they stop, instead of blinking in and out.
	let memory = egui::Id::unique(("typing-last", channel));
	let time = ui.input(|input| input.time);
	// The static-indicator tweak asks for no typing motion at all, entrance and exit included.
	let still =
		crate::interface_tweaks::on(ui.ctx(), extensions::InterfaceTweak::StaticTypingIndicator);
	let exit = if still {
		0.0
	} else {
		f64::from(crate::motion::scaled_time(
			ui.ctx(),
			crate::motion::Fx::Messages,
			1.6,
		))
	};
	let (segments, fade) = match segments(state, channel, now) {
		Some(segments) => {
			ui.ctx()
				.data_mut(|data| data.insert_temp(memory, (segments.clone(), time)));
			(segments, 1.0)
		}
		None => {
			let Some((last, seen)) = ui
				.ctx()
				.data(|data| data.get_temp::<(Vec<(String, Option<Id>)>, f64)>(memory))
				.filter(|(_, seen)| time - seen < exit)
			else {
				return;
			};
			ui.ctx().request_repaint();
			(last, 1.0 - ((time - seen) / exit) as f32)
		}
	};
	if !ui.is_rect_visible(rect) {
		return;
	}
	let shown = if still {
		1.0
	} else {
		crate::motion::appear(
			ui.ctx(),
			crate::motion::Fx::Messages,
			memory.with("appear"),
			2.0,
		)
	};
	let mark = crate::motion::paint_mark(ui);

	let response = ui.interact(
		rect,
		ui.make_persistent_id("typing-indicator"),
		egui::Sense::hover(),
	);
	let mut painter = ui.painter_at(rect);
	painter.multiply_opacity(egui::lerp(0.2..=1.0, shown).min(fade));
	// Three pulsing dots, Discord style; the animation runs only while someone is typing and
	// this window has focus. A background window, or a static-indicator tweak, paints them at
	// rest and asks for frames only at expiry.
	let animate = ui.input(|input| input.focused)
		&& !crate::interface_tweaks::on(
			ui.ctx(),
			extensions::InterfaceTweak::StaticTypingIndicator,
		)
		&& crate::motion::on(ui.ctx(), crate::motion::Fx::Messages);
	let dots_left = rect.left() + DOT_RADIUS + 2.0;
	for index in 0..3 {
		// A travelling wave: each dot lags the one before, lifting and brightening as it
		// peaks, instead of three dots pulsing in lockstep.
		let pose = if animate {
			crate::ui_fx::wave(time, index, DOT_PERIOD, 0.18, 2.2)
		} else {
			crate::ui_fx::Wave::STILL
		};
		let center = egui::pos2(
			dots_left + index as f32 * DOT_STEP,
			rect.center().y - pose.lift,
		);
		painter.circle_filled(
			center,
			DOT_RADIUS * pose.scale,
			colors.muted.gamma_multiply(pose.opacity),
		);
	}
	let text_left = dots_left + 2.0 * DOT_STEP + DOT_RADIUS + 8.0;
	let mut job = egui::text::LayoutJob::default();
	job.wrap.max_width = (rect.right() - text_left).max(0.0);
	job.wrap.max_rows = 1;
	job.wrap.break_anywhere = true;
	let strong = crate::design::semibold_family(ui.ctx());
	// With the typing role colors tweak, each typist's name takes their top colored role.
	let role_colors =
		crate::interface_tweaks::on(ui.ctx(), extensions::InterfaceTweak::TypingRoleColors)
			|| crate::built_in_plugins::on(ui.ctx(), "role-color-everywhere");
	// TypingTweaks puts each typist's picture in front of their name and makes the name a way
	// into their profile, when the timeline lends its avatar cache and profile card.
	let profile_names = crate::built_in_plugins::on(ui.ctx(), TYPING_TWEAKS);
	let avatars_on = profile_names && extras.is_some();
	// Each pictured name reserves its own space in the line, so the picture sits between the
	// names instead of over the dots or the text.
	let mut pictured: Vec<(Id, usize)> = Vec::new();
	let mut chars = 0;
	for (text, user) in &segments {
		let color = match user {
			Some(user) => role_colors
				.then(|| state.live_member_name_color(channel, *user))
				.flatten()
				.map_or(colors.text_strong, |rgb| {
					crate::design::role_name_color(rgb, background, colors.text_strong)
				}),
			None => colors.muted,
		};
		let avatar =
			avatars_on && matches!(user, Some(user) if typist(state, channel, *user).is_some());
		if let Some(user) = user
			&& avatar
		{
			pictured.push((*user, chars));
		}
		job.append(
			text,
			if avatar {
				AVATAR_GAP + AVATAR_SIZE
			} else {
				0.0
			},
			egui::TextFormat {
				font_id: egui::FontId::new(
					TEXT_SIZE,
					if user.is_some() {
						strong.clone()
					} else {
						egui::FontFamily::Proportional
					},
				),
				color,
				..Default::default()
			},
		);
		chars += text.chars().count();
	}
	let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
	let text_pos = egui::pos2(text_left, rect.center().y - galley.size().y / 2.0);
	painter.galley(text_pos, galley.clone(), colors.muted);
	if avatars_on && let Some(extras) = &mut extras {
		// The pictures ride the same opacity and slide as the line they belong to.
		let opacity = egui::lerp(0.2..=1.0, shown).min(fade);
		for (user, start) in pictured {
			let Some(person) = typist(state, channel, user) else {
				continue;
			};
			let left = text_pos.x
				+ galley
					.pos_from_cursor(egui::text::CCursor::new(start))
					.left();
			let avatar = egui::Rect::from_center_size(
				egui::pos2(left - AVATAR_GAP - AVATAR_SIZE / 2.0, rect.center().y),
				egui::Vec2::splat(AVATAR_SIZE),
			);
			let mut picture = ui.new_child(egui::UiBuilder::new().max_rect(avatar));
			picture.set_opacity(opacity);
			extras
				.avatars
				.paint_user(&mut picture, person, AVATAR_SIZE, avatar, state.demo);
		}
	}
	crate::motion::slide(
		ui,
		mark,
		egui::vec2(0.0, 8.0 * (1.0 - shown) + 4.0 * (1.0 - fade)),
	);
	// A typist's name is the person: clicking it opens their profile, as the member list and
	// message authors do, and the pointer says so before the click.
	if profile_names && let Some(extras) = &mut extras {
		let mut chars = 0;
		for (text, user) in &segments {
			let count = text.chars().count();
			let Some(user) = user else {
				chars += count;
				continue;
			};
			let left = text_pos.x
				+ galley
					.pos_from_cursor(egui::text::CCursor::new(chars))
					.left();
			let right = text_pos.x
				+ galley
					.pos_from_cursor(egui::text::CCursor::new(chars + count))
					.left();
			chars += count;
			let name = egui::Rect::from_x_y_ranges(left..=right, rect.y_range()).intersect(rect);
			if name.width() <= 0.0 {
				continue;
			}
			let response = ui
				.interact(
					name,
					ui.make_persistent_id(("typing-name", channel, *user)),
					egui::Sense::click(),
				)
				.on_hover_cursor(egui::CursorIcon::PointingHand);
			if let Some(person) = typist(state, channel, *user) {
				extras.profile.person_click(ui, &response, None, person);
			}
		}
	}
	response.widget_info(|| {
		let text: String = segments.iter().map(|(text, _)| text.as_str()).collect();
		egui::WidgetInfo::labeled(egui::Role::Label, true, text)
	});
	if let Some(deadline) = state.typing_deadline(now) {
		// Keep the dots moving until the earliest deadline, then go idle without repaints.
		// Unfocused, only the expiry itself is worth a frame; the dots hold still until then.
		let frame = std::time::Duration::from_millis(33);
		let delay = deadline.saturating_duration_since(now);
		ui.ctx()
			.request_repaint_after(if animate { delay.min(frame) } else { delay });
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use client_core::{auth::AuthState, typing::Signal};
	use model::{Channel, Freshness, User};
	use std::time::{Duration, SystemTime};

	fn state() -> State {
		State {
			auth: AuthState::Authenticated,
			gateway_connected: true,
			freshness: Freshness::Fresh,
			selected: Some(Id(10)),
			user: Some(User {
				id: Id(99),
				name: "You".into(),
				avatar: None,
				webhook: false,
				kind: Default::default(),
				discriminator: 0,
				username: None,
				primary_guild: None,
				cosmetics: None,
			}),
			channels: vec![Channel {
				topic: String::new(),
				nsfw: false,
				user_limit: None,
				bitrate: None,
				slowmode: 0,
				id: Id(10),
				guild: None,
				parent_id: None,
				kind: 1,
				position: 0,
				name: "Synthetic typing conversation".into(),
				last_message: None,
				member_list_id: None,
				tags: None,
				message_count: None,
				icon: None,
				recipients: vec![
					User {
						id: Id(1),
						name: "Alex".into(),
						avatar: None,
						webhook: false,
						kind: Default::default(),
						discriminator: 0,
						username: None,
						primary_guild: None,
						cosmetics: None,
					},
					User {
						id: Id(2),
						name: "Robin".into(),
						avatar: None,
						webhook: false,
						kind: Default::default(),
						discriminator: 0,
						username: None,
						primary_guild: None,
						cosmetics: None,
					},
					User {
						id: Id(3),
						name: "Long name\n".repeat(100),
						avatar: None,
						webhook: false,
						kind: Default::default(),
						discriminator: 0,
						username: None,
						primary_guild: None,
						cosmetics: None,
					},
				],
			}],
			..Default::default()
		}
	}

	#[test]
	fn typist_names_carry_their_person_for_role_colors() {
		let now = Instant::now();
		let mut state = state();
		for user in [1, 2] {
			state.observe_typing_at(
				Signal {
					channel: Id(10),
					user: Id(user),
					timestamp: 1_000,
				},
				SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
				now,
			);
		}
		let people: Vec<_> = segments(&state, Id(10), now)
			.unwrap()
			.into_iter()
			.filter_map(|(text, user)| user.map(|user| (text, user)))
			.collect();
		assert_eq!(people, [("Alex".into(), Id(1)), ("Robin".into(), Id(2))]);
		assert_eq!(
			state.live_member_name_color(Id(10), Id(1)),
			None,
			"a direct message has no roles to color by"
		);
	}

	#[test]
	fn typist_role_color_follows_the_live_assignment() {
		use model::{Member, MemberList, MemberSlot, permissions as p};

		let mut state = state();
		let channel = Id(10);
		let guild = Id(20);
		state.channels[0].guild = Some(guild);
		state.guilds.push(model::Guild {
			id: guild,
			name: "Synthetic guild".into(),
			banner: None,
			default_message_notifications: None,
			stickers: None,
			emojis: None,
			icon: None,
		});
		let user = state.channels[0].recipients[0].clone();
		let id = user.id;
		let role = |id, position, color| p::Role {
			id: Id(id),
			bits: 0,
			name: "Synthetic role".into(),
			color,
			secondary_color: None,
			tertiary_color: None,
			position,
			hoist: false,
			managed: false,
		};
		state.permissions.guilds.insert(
			guild,
			p::Guild {
				id: guild,
				owner: Some(Id(99)),
				member: None,
				roles: Some(vec![
					role(21, 1, 0x334455),
					role(22, 2, 0xffffff),
					role(23, 3, 0),
				]),
			},
		);
		let member = Member {
			user,
			roles: vec![Id(21), Id(22), Id(23)],
			nick: None,
			status: None,
			custom_status: None,
			activities: Vec::new(),
			clients: Default::default(),
		};
		state.members = Some(MemberList {
			guild: Some(guild),
			channel,
			request: 1,
			start: 0,
			slots: vec![Some(MemberSlot::Person(member))],
			total: 1,
			lazy: false,
			freshness: Freshness::Fresh,
			groups: Vec::new(),
			ranges: Vec::new(),
		});
		assert_eq!(state.live_member_name_color(channel, id), Some(0xffffff));
		let now = Instant::now();
		state.observe_typing_at(
			Signal {
				channel,
				user: id,
				timestamp: 1_000,
			},
			SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
			now,
		);
		let ctx = egui::Context::default();
		let background = egui::Color32::WHITE;
		for (tweak, built_in) in [
			(None, None),
			(Some(extensions::InterfaceTweak::TypingRoleColors), None),
			(None, Some("role-color-everywhere")),
		] {
			let enabled = tweak.is_some() || built_in.is_some();
			crate::interface_tweaks::publish(
				&ctx,
				&std::sync::Arc::new(tweak.into_iter().collect()),
			);
			let ids: std::collections::BTreeSet<String> =
				built_in.into_iter().map(str::to_owned).collect();
			crate::built_in_plugins::publish(&ctx, &std::sync::Arc::new(ids));
			let mut expected = None;
			let output = ctx.run_ui(Default::default(), |ui| {
				let colors = crate::design::palette(ui);
				let name_color = if enabled {
					crate::design::role_name_color(0xffffff, background, colors.text_strong)
				} else {
					colors.text_strong
				};
				expected = Some((name_color, colors.muted));
				let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(350.0, 30.0));
				overlay_with(ui, rect, &state, channel, now, background, None);
			});
			let (name_color, muted) = expected.unwrap();
			let job = output
				.shapes
				.iter()
				.find_map(|shape| match &shape.shape {
					egui::Shape::Text(text) if text.galley.job.text == "Alex is typing…" => {
						Some(&text.galley.job)
					}
					_ => None,
				})
				.expect("typing indicator is painted");
			assert!(
				job.sections.iter().any(|part| &job.text
					[part.byte_range.start.0..part.byte_range.end.0]
					== "Alex")
			);
			for part in &job.sections {
				let actual = part.format.color;
				if &job.text[part.byte_range.start.0..part.byte_range.end.0] == "Alex" {
					assert_eq!(actual, name_color);
					if enabled {
						assert_ne!(actual, background, "white roles remain visible");
					}
				} else {
					assert_eq!(actual, muted);
				}
			}
			output.drop_without_applying_deltas();
		}
		let Some(MemberSlot::Person(member)) = &mut state.members.as_mut().unwrap().slots[0] else {
			unreachable!();
		};
		member.roles.retain(|&role| role != Id(22));
		assert_eq!(state.live_member_name_color(channel, id), Some(0x334455));
		state.members = None;
		assert_eq!(state.live_member_name_color(channel, id), None);
	}

	/// TypingTweaks gives each typist a picture in front of their name and opens that person's
	/// profile when the name is clicked, the way message authors already do.
	#[test]
	fn typing_tweaks_pictures_the_typist_and_opens_their_profile_on_a_click() {
		let now = Instant::now();
		let mut state = state();
		state.observe_typing_at(
			Signal {
				channel: Id(10),
				user: Id(1),
				timestamp: 1_000,
			},
			SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
			now,
		);
		let ctx = egui::Context::default();
		let ids: std::collections::BTreeSet<String> = [TYPING_TWEAKS.to_owned()].into();
		crate::built_in_plugins::publish(&ctx, &std::sync::Arc::new(ids));
		let mut avatars = crate::avatars::Avatars::default();
		let mut profile = crate::profiles::ProfileSession::default();
		let mut opened = None;
		for pass in 0..3 {
			// The first two frames lay the line out; the third clicks the first name.
			let pos = egui::pos2(58.0, 100.0 - OVERLAY_HEIGHT / 2.0);
			let press = |pressed| egui::Event::PointerButton {
				pos,
				button: egui::PointerButton::Primary,
				pressed,
				modifiers: egui::Modifiers::NONE,
			};
			let events = if pass == 2 {
				vec![egui::Event::PointerMoved(pos), press(true), press(false)]
			} else {
				vec![]
			};
			let output = ctx.run_ui(
				egui::RawInput {
					events,
					screen_rect: Some(egui::Rect::from_min_size(
						egui::Pos2::ZERO,
						egui::vec2(600.0, 100.0),
					)),
					..Default::default()
				},
				|ui| {
					let rect = egui::Rect::from_min_size(
						egui::pos2(0.0, 100.0 - OVERLAY_HEIGHT),
						egui::vec2(600.0, OVERLAY_HEIGHT),
					);
					overlay_with(
						ui,
						rect,
						&state,
						Id(10),
						now,
						crate::design::palette(ui).chat,
						Some(Extras {
							avatars: &mut avatars,
							profile: &mut profile,
						}),
					);
				},
			);
			opened = profile.open_user().map(|user| user.id);
			output.drop_without_applying_deltas();
		}
		assert_eq!(opened, Some(Id(1)), "the clicked name opens that person");
	}

	#[test]
	fn bounded_names_and_expiry_render_without_idle_repaints_or_scope_leaks() {
		let now = Instant::now();
		let wall = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
		let mut state = state();
		for user in 1..=8 {
			state.observe_typing_at(
				Signal {
					channel: Id(10),
					user: Id(user),
					timestamp: 1_000,
				},
				wall,
				now,
			);
		}
		let text = label(&state, Id(10), now).unwrap();
		assert!(text.starts_with("Alex, Robin, Long name"));
		assert!(text.ends_with("and 5 others are typing…"));
		assert!(!text.contains('\n'));
		assert!(text.chars().count() < 160);
		assert!(label(&state, Id(11), now).is_none());
		for (width, focused) in [(160.0, true), (760.0, true), (760.0, false)] {
			let ctx = egui::Context::default();
			let mut row_height = None;
			for expired in [false, true] {
				// Time keeps rising across both runs: the exit fade (1.6 s) only completes
				// once the clock passes the moment the typing line was last seen.
				let start = if expired { 3.7 } else { 0.0 };
				let instant = if expired {
					now + Duration::from_secs(11)
				} else {
					now
				};
				for pass in 0..5 {
					let output = ctx.run_ui(
						egui::RawInput {
							focused,
							time: Some(start + pass as f64 * 0.5),
							screen_rect: Some(egui::Rect::from_min_size(
								egui::Pos2::ZERO,
								egui::vec2(width, 100.0),
							)),
							..Default::default()
						},
						|ui| {
							let rect = egui::Rect::from_min_size(
								egui::pos2(0.0, 100.0 - OVERLAY_HEIGHT),
								egui::vec2(width, OVERLAY_HEIGHT),
							);
							overlay_with(
								ui,
								rect,
								&state,
								Id(10),
								instant,
								crate::design::palette(ui).chat,
								None,
							);
							assert!(rect.width() <= width);
							assert_eq!(*row_height.get_or_insert(rect.height()), rect.height());
						},
					);
					assert!(output.platform_output.commands.is_empty());
					let rendered = output.shapes.iter().any(|shape| {
						matches!(&shape.shape,
                        egui::Shape::Text(text) if text.galley.job.text.contains("typing"))
					});
					assert_eq!(
						rendered, !expired,
						"pass={pass} width={width} expired={expired}"
					);
					if pass == 4 {
						let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
						if expired {
							assert_eq!(delay, Duration::MAX, "pass={pass} width={width}");
						} else if focused {
							// Animation frames only while the window has focus. An in-progress
							// fade may ask for the next frame immediately (0ns), which is still
							// an animation request, unlike the idle expiry delay.
							assert!(
								delay <= Duration::from_millis(80),
								"delay={delay:?} pass={pass} width={width}"
							);
						} else {
							assert!(
								delay > Duration::from_millis(80)
									&& delay <= Duration::from_secs(10),
								"an unfocused window must not ask for animation frames"
							);
						}
					}
					output.drop_without_applying_deltas();
				}
			}
		}
		state.gateway_connected = false;
		assert!(label(&state, Id(10), now).is_none());
		state.gateway_connected = true;
		state.selected = Some(Id(11));
		assert!(label(&state, Id(10), now).is_none());
		state.selected = Some(Id(10));
		state.freshness = Freshness::Stale;
		assert!(label(&state, Id(10), now).is_none());
	}

	/// Checks that the static-indicator tweak keeps a focused window's dots still and asks
	/// for no animation frames, in the chat indicator and the avatar typing badge.
	#[test]
	fn static_typing_tweak_stills_dots_without_animation_frames() {
		let now = Instant::now();
		let mut state = state();
		state.observe_typing_at(
			Signal {
				channel: Id(10),
				user: Id(1),
				timestamp: 1_000,
			},
			SystemTime::UNIX_EPOCH + Duration::from_secs(1_000),
			now,
		);
		let tweaks = |on: bool| {
			std::sync::Arc::new(
				on.then_some(extensions::InterfaceTweak::StaticTypingIndicator)
					.into_iter()
					.collect(),
			)
		};
		let run = |ctx: &egui::Context, time: f64, on: bool| {
			let output = ctx.run_ui(
				egui::RawInput {
					focused: true,
					time: Some(time),
					screen_rect: Some(egui::Rect::from_min_size(
						egui::Pos2::ZERO,
						egui::vec2(400.0, 100.0),
					)),
					..Default::default()
				},
				|ui| {
					crate::interface_tweaks::publish(ui.ctx(), &tweaks(on));
					let rect = egui::Rect::from_min_size(
						egui::pos2(0.0, 100.0 - OVERLAY_HEIGHT),
						egui::vec2(400.0, OVERLAY_HEIGHT),
					);
					overlay_with(
						ui,
						rect,
						&state,
						Id(10),
						now,
						crate::design::palette(ui).chat,
						None,
					);
					crate::profiles::typing_badge(
						ui,
						egui::Rect::from_min_size(egui::pos2(300.0, 0.0), egui::vec2(40.0, 40.0)),
						Some("online"),
						egui::Color32::BLACK,
					);
				},
			);
			let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
			let dots: Vec<String> = output
				.shapes
				.iter()
				.filter(|shape| matches!(shape.shape, egui::Shape::Circle(_)))
				.map(|shape| format!("{:?}", shape.shape))
				.collect();
			output.drop_without_applying_deltas();
			(delay, dots)
		};
		for on in [false, true] {
			let ctx = egui::Context::default();
			// The first two frames always ask for another; later ones show the steady request.
			run(&ctx, 0.0, on);
			run(&ctx, 0.05, on);
			let (_, first) = run(&ctx, 0.1, on);
			let (delay, later) = run(&ctx, 0.5, on);
			assert_eq!(first.len(), 6, "three chat dots and three badge dots");
			if on {
				assert_eq!(first, later, "still dots do not change over time");
				assert!(
					delay >= Duration::from_millis(1000),
					"no animation frames: {delay:?}"
				);
			} else {
				assert_ne!(first, later, "dots pulse without the tweak");
				assert!(delay <= Duration::from_millis(80));
			}
		}
	}

	#[test]
	fn a_local_friend_nickname_names_the_typist() {
		let now = Instant::now();
		let wall = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
		let mut state = state();
		let friend = state.channels[0].recipients[0].clone();
		let apply = |state: &mut State, event: client_core::user_actions::Event| {
			state.apply(client_core::Envelope {
				generation: state.generation,
				event: client_core::Event::UserAction(event),
			});
		};
		apply(
			&mut state,
			client_core::user_actions::Event::Friends(Some(vec![(
				friend.clone(),
				"synthetic.friend".into(),
			)])),
		);
		apply(
			&mut state,
			client_core::user_actions::Event::Nickname {
				user: friend.id,
				text: "Bestie".into(),
			},
		);
		assert_eq!(state.conversation_name(&state.channels[0]), "Bestie");
		let signal = Signal {
			channel: Id(10),
			user: friend.id,
			timestamp: 1_000,
		};
		state.observe_typing_at(signal, wall, now);
		assert_eq!(
			label(&state, Id(10), now).as_deref(),
			Some("Bestie is typing…")
		);
		// A cleared nickname falls back to the name the conversation otherwise shows.
		apply(
			&mut state,
			client_core::user_actions::Event::Nickname {
				user: friend.id,
				text: String::new(),
			},
		);
		assert_eq!(
			label(&state, Id(10), now).as_deref(),
			Some("Alex is typing…")
		);
	}

	#[test]
	fn a_message_the_person_wrote_names_them_before_one_that_merely_mentions_them() {
		let mut state = state();
		let channel = Id(60);
		let mut typist = state.channels[0].recipients[0].clone();
		typist.id = Id(7);
		typist.name = "Synthetic typist".into();
		state.channels.push(Channel {
			topic: String::new(),
			nsfw: false,
			user_limit: None,
			bitrate: None,
			slowmode: 0,
			id: channel,
			guild: Some(Id(50)),
			parent_id: None,
			kind: 0,
			position: 0,
			name: "synthetic-channel".into(),
			last_message: None,
			member_list_id: None,
			tags: None,
			message_count: None,
			icon: None,
			recipients: Vec::new(),
		});
		// The typist is a friend with a private nickname; the member window stays unloaded.
		let apply = |state: &mut State, event: client_core::user_actions::Event| {
			state.apply(client_core::Envelope {
				generation: state.generation,
				event: client_core::Event::UserAction(event),
			});
		};
		apply(
			&mut state,
			client_core::user_actions::Event::Relationships(Some(vec![])),
		);
		apply(
			&mut state,
			client_core::user_actions::Event::Friends(Some(vec![(
				typist.clone(),
				"synthetic.typist".into(),
			)])),
		);
		apply(
			&mut state,
			client_core::user_actions::Event::Nickname {
				user: typist.id,
				text: "Private name".into(),
			},
		);
		// An earlier message only mentions them; a later one is theirs and carries a server
		// nickname, which is what their author label shows.
		let mut mention = test_support::message(1, channel);
		mention.author.id = Id(8);
		mention.mentions = vec![typist.clone()];
		state.timeline.insert(mention, false, false).unwrap();
		let mut authored = test_support::message(2, channel);
		authored.author = typist.clone();
		authored.author_nick = Some("Server nick".into());
		state.timeline.insert(authored, false, false).unwrap();
		assert_eq!(state.user_display_name(&typist), "Private name");
		assert_eq!(name(&state, channel, typist.id), Some("Server nick"));
	}

	#[test]
	fn unknown_typist_uses_generic_label_and_composer_keeps_draft_without_commands() {
		let now = Instant::now();
		let wall = SystemTime::now();
		let mut state = state();
		state.demo = true;
		let timestamp = wall
			.duration_since(SystemTime::UNIX_EPOCH)
			.unwrap()
			.as_secs();
		state.observe_typing_at(
			Signal {
				channel: Id(10),
				user: Id(8),
				timestamp,
			},
			wall,
			now,
		);
		assert_eq!(
			label(&state, Id(10), now).as_deref(),
			Some("Someone is typing…")
		);
		state.drafts.insert(Id(10), "My unsent draft".into());
		let mut messaging = crate::MessagingUi::default();
		let ctx = egui::Context::default();
		for pass in 0..3 {
			let mut commands = vec![];
			let mut output = ctx.run_ui(
				egui::RawInput {
					screen_rect: Some(egui::Rect::from_min_size(
						egui::Pos2::ZERO,
						egui::vec2(900.0, 500.0),
					)),
					..Default::default()
				},
				|ui| commands.extend(messaging.show(ui, &mut state)),
			);
			output.textures_delta.clear();
			assert!(
				commands.iter().all(|command| matches!(
					command,
					client_core::Command::ApplicationCommands { .. }
						| client_core::Command::UserApplicationCommands { .. }
				)),
				"typing and drafting must not emit user actions"
			);
			assert!(output.platform_output.commands.is_empty());
			if pass > 0 {
				assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
                    egui::Shape::Text(text) if text.galley.job.text == "Someone is typing…")));
			}
			assert_eq!(state.drafts[&Id(10)], "My unsent draft");
			assert!(messaging.draft_changes.is_empty());
			output.drop_without_applying_deltas();
		}
	}
}
