//! ServerInfo and PermissionsViewer dialogs, opened from server menus while those built-in
//! plugins are on. Both only read what this session already knows about the server.
use crate::{design, dialog, icons};
use client_core::State;
use egui::RichText;
use model::{Id, permissions as p};

/// Discord's snowflake epoch in Unix milliseconds.
const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;

/// Discord's names for the permissions a member can hold, in its settings order.
const PERMISSIONS: &[(u128, &str)] = &[
	(p::ADMINISTRATOR, "Administrator"),
	(p::VIEW_CHANNEL, "View Channels"),
	(p::MANAGE_CHANNELS, "Manage Channels"),
	(p::MANAGE_ROLES, "Manage Roles"),
	(p::CREATE_GUILD_EXPRESSIONS, "Create Expressions"),
	(p::MANAGE_GUILD_EXPRESSIONS, "Manage Expressions"),
	(p::VIEW_AUDIT_LOG, "View Audit Log"),
	(p::MANAGE_WEBHOOKS, "Manage Webhooks"),
	(p::MANAGE_GUILD, "Manage Server"),
	(1 << 0, "Create Invite"),
	(p::CHANGE_NICKNAME, "Change Nickname"),
	(p::MANAGE_NICKNAMES, "Manage Nicknames"),
	(p::KICK_MEMBERS, "Kick Members"),
	(p::BAN_MEMBERS, "Ban Members"),
	(p::MODERATE_MEMBERS, "Timeout Members"),
	(p::SEND_MESSAGES, "Send Messages"),
	(p::SEND_MESSAGES_IN_THREADS, "Send Messages in Threads"),
	(p::CREATE_PUBLIC_THREADS, "Create Public Threads"),
	(p::CREATE_PRIVATE_THREADS, "Create Private Threads"),
	(p::EMBED_LINKS, "Embed Links"),
	(p::ATTACH_FILES, "Attach Files"),
	(p::ADD_REACTIONS, "Add Reactions"),
	(p::USE_EXTERNAL_EMOJIS, "Use External Emoji"),
	(p::USE_EXTERNAL_STICKERS, "Use External Stickers"),
	(
		p::MENTION_EVERYONE,
		"Mention @everyone, @here and All Roles",
	),
	(p::MANAGE_MESSAGES, "Manage Messages"),
	(p::PIN_MESSAGES, "Pin Messages"),
	(p::BYPASS_SLOWMODE, "Bypass Slowmode"),
	(p::MANAGE_THREADS, "Manage Threads"),
	(p::READ_MESSAGE_HISTORY, "Read Message History"),
	(p::SEND_TTS_MESSAGES, "Send Text-to-Speech Messages"),
	(p::SEND_POLLS, "Create Polls"),
	(p::USE_APPLICATION_COMMANDS, "Use Application Commands"),
	(p::CONNECT, "Connect"),
	(p::SPEAK, "Speak"),
	(p::STREAM, "Video"),
	(p::USE_VAD, "Use Voice Activity"),
	(1 << 8, "Priority Speaker"),
	(p::MUTE_MEMBERS, "Mute Members"),
	(p::DEAFEN_MEMBERS, "Deafen Members"),
	(p::MOVE_MEMBERS, "Move Members"),
];

/// Unix seconds a snowflake was created at.
fn created_at(id: Id) -> i64 {
	(((id.0 >> 22) + DISCORD_EPOCH_MS) / 1000) as i64
}

/// Names of the roles that grant `bit` to a member holding `member_roles`: `@everyone`
/// first, then the member's roles from highest to lowest.
fn granting_roles<'a>(
	roles: &'a [p::Role],
	member_roles: &[Id],
	guild: Id,
	bit: u128,
) -> Vec<&'a str> {
	let mut held: Vec<&p::Role> = roles
		.iter()
		.filter(|role| role.bits & bit != 0)
		.filter(|role| role.id == guild || member_roles.contains(&role.id))
		.collect();
	held.sort_by(|a, b| {
		(a.id != guild)
			.cmp(&(b.id != guild))
			.then(b.position.cmp(&a.position))
	});
	held.into_iter()
		.map(|role| {
			if role.id == guild {
				"@everyone"
			} else {
				role.name.as_str()
			}
		})
		.collect()
}

fn now() -> i64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |duration| duration.as_secs().min(i64::MAX as u64) as i64)
}

/// A member's shown name from this session's member list, if listed.
fn member_name(state: &State, user: Id) -> Option<String> {
	state
		.members
		.as_ref()?
		.slots
		.iter()
		.flatten()
		.find_map(|slot| match slot {
			model::MemberSlot::Person(member) if member.user.id == user => Some(
				member
					.nick
					.clone()
					.filter(|nick| !nick.is_empty())
					.unwrap_or_else(|| member.user.name.clone()),
			),
			_ => None,
		})
}

fn fact(ui: &mut egui::Ui, label: &str, value: &str) {
	let colors = design::palette(ui);
	ui.horizontal(|ui| {
		ui.add_sized(
			egui::vec2(120.0, 20.0),
			egui::Label::new(
				RichText::new(label.to_uppercase())
					.monospace()
					.size(11.0)
					.color(colors.muted),
			),
		);
		ui.add(egui::Label::new(RichText::new(value).size(14.0).color(colors.text)).wrap());
	});
}

/// Shows Server info; true when it should close.
pub(crate) fn info(ctx: &egui::Context, state: &State, guild: Id) -> bool {
	let Some(server) = state.guilds.iter().find(|g| g.id == guild) else {
		return true;
	};
	let me = state.user.as_ref().map(|user| user.id);
	let meta = state.permissions.guilds.get(&guild);
	let owner = meta.and_then(|meta| meta.owner).map(|owner| {
		if Some(owner) == me {
			"You".to_owned()
		} else {
			member_name(state, owner).unwrap_or_else(|| format!("User {owner}"))
		}
	});
	let created = created_at(guild);
	let channels: Vec<_> = state
		.channels
		.iter()
		.filter(|channel| channel.guild == Some(guild))
		.collect();
	let count = |kinds: &[u8]| {
		channels
			.iter()
			.filter(|channel| kinds.contains(&channel.kind))
			.count()
	};
	let members = state
		.members
		.as_ref()
		.filter(|list| list.guild == Some(guild) && !list.groups.is_empty())
		.map(|list| crate::built_in_plugins::member_counts(&list.groups));
	let roles = state
		.guild_roles(guild)
		.map(|roles| roles.iter().filter(|role| role.id != guild).count());
	let response = dialog::Dialog::new("built-in-server-info", server.name.clone())
		.subtitle("Server info")
		.icon(icons::Icon::Servers)
		.width(460.0)
		.show(ctx, |d| {
			d.content(|ui| {
				ui.spacing_mut().item_spacing.y = 8.0;
				fact(
					ui,
					"Created",
					&format!(
						"{} ({})",
						crate::local_time::discord_timestamp(created, b'D').unwrap_or_default(),
						crate::local_time::discord_timestamp(created, b'R').unwrap_or_default()
					),
				);
				fact(ui, "Owner", owner.as_deref().unwrap_or("Not known yet"));
				fact(
					ui,
					"Members",
					&match members {
						Some((online, Some(total))) => format!("{total} ({online} online)"),
						Some((online, None)) => format!("{online} online"),
						None => "Open the server to load the member list".to_owned(),
					},
				);
				fact(
					ui,
					"Channels",
					&format!(
						"{} text · {} voice · {} forum · {} categories",
						count(&[0, 5]),
						count(&[2, 13]),
						count(&[15, 16]),
						count(&[4])
					),
				);
				fact(
					ui,
					"Roles",
					&roles.map_or_else(|| "Not known yet".to_owned(), |n| n.to_string()),
				);
				fact(
					ui,
					"Expressions",
					&format!(
						"{} emoji · {} stickers",
						server.emojis.as_ref().map_or(0, Vec::len),
						server.stickers.as_ref().map_or(0, Vec::len)
					),
				);
				fact(ui, "Server ID", &guild.to_string());
			});
		});
	response.close
}

/// Shows View permissions for this account; true when it should close.
pub(crate) fn permissions(ctx: &egui::Context, state: &State, guild: Id) -> bool {
	let Some(server) = state.guilds.iter().find(|g| g.id == guild) else {
		return true;
	};
	let me = state.user.as_ref().map(|user| user.id);
	let meta = state.permissions.guilds.get(&guild);
	// Server-wide bits ignore channel overwrites; an empty overwrite list asks for exactly that.
	let server_bits = meta
		.zip(me)
		.and_then(|(meta, me)| p::effective(meta, me, Some(&[]), now()));
	let channel = state
		.selected
		.and_then(|id| state.channel(id))
		.filter(|channel| channel.guild == Some(guild));
	let roles = meta.and_then(|meta| meta.roles.as_deref()).unwrap_or(&[]);
	let member_roles = meta
		.and_then(|meta| meta.member.as_ref())
		.map_or(&[][..], |member| member.roles.as_slice());
	let owner = meta
		.and_then(|meta| meta.owner)
		.is_some_and(|owner| Some(owner) == me);
	let response = dialog::Dialog::new("built-in-permissions", server.name.clone())
		.subtitle(match channel {
			Some(channel) => format!("Your permissions in #{}", channel.name),
			None => "Your permissions, server-wide".to_owned(),
		})
		.icon(icons::Icon::Lock)
		.width(520.0)
		.show(ctx, |d| {
			d.content(|ui| {
				let colors = design::palette(ui);
				if server_bits.is_none() {
					dialog::notice(
						ui,
						dialog::Level::Warning,
						"Your roles here are not known yet. Open the server and try again.",
					);
					return;
				}
				if owner {
					dialog::hint(ui, "You own this server, so you have every permission.");
				} else if server_bits.is_some_and(|bits| bits & p::ADMINISTRATOR != 0) {
					dialog::hint(ui, "Administrator gives you every permission.");
				}
				if channel.is_some() {
					dialog::hint(
						ui,
						"Results include this channel's overwrites. Role names show where the server-wide permission comes from.",
					);
				}
				ui.add_space(6.0);
				egui::ScrollArea::vertical()
					.max_height(420.0)
					.auto_shrink([false, true])
					.show(ui, |ui| {
						for (bit, name) in PERMISSIONS {
							let allowed = match channel {
								Some(channel) => state.permission(channel.id, *bit) == Some(true),
								None => server_bits.is_some_and(|bits| bits & bit == *bit),
							};
							let via = granting_roles(roles, member_roles, guild, *bit);
							ui.horizontal(|ui| {
								let (mark, _) = ui.allocate_exact_size(
									egui::vec2(10.0, 10.0),
									egui::Sense::hover(),
								);
								ui.painter().rect_filled(
									mark,
									0.0,
									if allowed {
										colors.positive
									} else {
										colors.border
									},
								);
								ui.label(RichText::new(*name).size(14.0).color(if allowed {
									colors.text
								} else {
									colors.muted
								}));
								if !via.is_empty() {
									ui.add(
										egui::Label::new(
											RichText::new(via.join(", "))
												.size(12.0)
												.color(colors.muted),
										)
										.truncate(),
									);
								}
							});
						}
					});
			});
		});
	response.close
}

#[cfg(test)]
mod tests {
	use super::*;

	fn role(id: u64, bits: u128, position: i32) -> p::Role {
		p::Role {
			id: Id(id),
			bits,
			name: format!("role-{id}"),
			color: 0,
			secondary_color: None,
			tertiary_color: None,
			position,
			hoist: false,
			managed: false,
		}
	}

	#[test]
	fn granting_roles_name_everyone_and_held_roles_only_highest_first() {
		let guild = Id(1);
		let roles = [
			role(1, p::SEND_MESSAGES, 0),
			role(2, p::SEND_MESSAGES, 1),
			role(3, p::SEND_MESSAGES, 5),
			role(4, p::SEND_MESSAGES, 9),
		];
		// Role 4 also grants it, but this member does not hold it.
		assert_eq!(
			granting_roles(&roles, &[Id(2), Id(3)], guild, p::SEND_MESSAGES),
			["@everyone", "role-3", "role-2"]
		);
		assert!(granting_roles(&roles, &[Id(2)], guild, p::BAN_MEMBERS).is_empty());
	}

	#[test]
	fn snowflakes_convert_to_their_creation_time() {
		// Discord's documented example snowflake, created 2016-04-30 11:18:25.796 UTC.
		assert_eq!(created_at(Id(175928847299117063)), 1_462_015_105);
	}
}
