//! One active conversation's received application commands. Never persisted or auto-run.
use crate::{
	Command, State,
	auth::{AuthState, Failure},
	interactions,
};
use model::{Freshness, Id, application_commands as schema};
use std::time::{Duration, Instant};

/// How long a per-guild (or per-bot-DM) command index stays fresh. Context-menu commands
/// appear and disappear as bots deploy them, so the index is refreshed on the next visit
/// after this window rather than kept for the whole session.
pub const CATALOG_TTL: Duration = Duration::from_secs(5 * 60);

// The account command index supplies the current user's override, role overrides,
// and channel overrides. Threads inherit the parent channel's command rules.
// https://docs.discord.com/developers/interactions/application-commands#permissions
fn overrides(
	permissions: &schema::CommandPermissions,
	roles: &[Id],
	guild: Id,
	channel: Id,
) -> (Option<bool>, Option<bool>) {
	let target = permissions.user.or_else(|| {
		if permissions.roles.is_empty() {
			return None;
		}
		roles
			.iter()
			.filter_map(|id| permissions.roles.get(id))
			.copied()
			.reduce(|allowed, next| allowed || next)
			.or_else(|| permissions.roles.get(&guild).copied())
	});
	let location = permissions
		.channels
		.get(&channel)
		.or_else(|| permissions.channels.get(&Id(guild.0 - 1)))
		.copied();
	(target, location)
}

/// One guild's (or one bot DM's) command index. Permissions are re-evaluated live from
/// `State::permissions`, so member, role and channel updates never invalidate the index;
/// only a scope change, a session reset or an explicit refresh replaces it.
#[derive(Default)]
pub struct Catalog {
	/// Guild id for guild channels, the channel id for a bot DM.
	pub scope: Option<Id>,
	pub request: u64,
	pub loading: bool,
	/// When the last result landed; `None` until the first one does.
	pub loaded_at: Option<Instant>,
	pub commands: Vec<schema::Command>,
	pub error: Option<&'static str>,
}
impl Catalog {
	pub fn clear(&mut self) {
		self.request = self.request.wrapping_add(1);
		self.scope = None;
		self.loading = false;
		self.loaded_at = None;
		self.commands = Vec::new();
		self.error = None;
	}
	/// Whether a loaded index is old enough to refresh on the next visit.
	pub fn stale(&self) -> bool {
		self.loaded_at
			.is_none_or(|loaded| loaded.elapsed() >= CATALOG_TTL)
	}
	/// Drop the index only when it belongs to another guild or conversation.
	pub fn retain(&mut self, scope: Option<Id>) {
		if self.scope.is_some() && self.scope != scope {
			self.clear();
		}
	}
}

impl State {
	/// Whether this DM row belongs to a bot or app account.
	fn dm_has_bot(channel: &model::Channel) -> bool {
		channel.recipients.iter().any(|user| {
			matches!(
				user.kind,
				model::AccountKind::Bot | model::AccountKind::App | model::AccountKind::VerifiedBot
			)
		})
	}
	/// Discord's interaction context for a conversation: 0 GUILD, 1 BOT_DM,
	/// 2 PRIVATE_CHANNEL (a DM with a non-bot, or a group DM).
	pub fn application_command_context(&self, channel: Id) -> Option<u8> {
		self.channel(channel).map(|channel| {
			if channel.guild.is_some() {
				0
			} else if channel.kind == 1 && Self::dm_has_bot(channel) {
				1
			} else {
				2
			}
		})
	}
	/// Whether the guild (or bot-DM) index applies to this conversation.
	fn guild_catalog_applicable(&self, channel: Id) -> bool {
		self.channel(channel).is_some_and(|c| {
			c.guild.map_or_else(
				|| c.kind == 1 && Self::dm_has_bot(c),
				|_| {
					self.permission(channel, model::permissions::USE_APPLICATION_COMMANDS)
						== Some(true)
				},
			)
		})
	}
	/// Whether the account's own user-install index applies to this conversation.
	fn user_catalog_applicable(&self, channel: Id) -> bool {
		self.channel(channel).is_some_and(|c| {
			c.guild.is_none()
				|| self.permission(channel, model::permissions::USE_EXTERNAL_APPS) == Some(true)
		})
	}
	/// Shared by command discovery and submission; Discord remains authoritative.
	pub fn can_use_application_command(&self, channel: Id, command: &schema::Command) -> bool {
		if !matches!(command.kind, 1..=3) || !self.can_request_application_commands(channel) {
			return false;
		}
		let Some(channel) = self.channel(channel) else {
			return false;
		};
		let Some(context) = self.application_command_context(channel.id) else {
			return false;
		};
		if command.guild_id.is_some() && command.guild_id != channel.guild
			|| command
				.contexts
				.as_ref()
				.is_some_and(|contexts| !contexts.contains(&context))
		{
			return false;
		}
		let Some(guild) = channel.guild else {
			return true;
		};
		// Apps installed to the reader's own account need the external-apps permission
		// inside a server; only guild-installed commands use the guild permission layers.
		if command.user_installed {
			return self.permission(channel.id, model::permissions::USE_EXTERNAL_APPS)
				== Some(true);
		}
		if self.permission(channel.id, model::permissions::USE_APPLICATION_COMMANDS) != Some(true) {
			return false;
		}
		if self.guild_permission(guild, model::permissions::ADMINISTRATOR) {
			return true;
		}
		let Some(member) = self
			.permissions
			.guilds
			.get(&guild)
			.and_then(|g| g.member.as_ref())
		else {
			return false;
		};
		let Some(target_channel) = self.overwrite_target(channel) else {
			return false;
		};
		let mut allowed = command
			.default_member_permissions
			.is_none_or(|bits| bits != 0 && self.permission(channel.id, bits) == Some(true));
		let (app_target, app_location) = overrides(
			&command.application_permissions,
			&member.roles,
			guild,
			target_channel,
		);
		// An application allow preserves the command's default member requirement;
		// an explicit command overwrite can replace that requirement.
		if app_target == Some(false) {
			allowed = false;
		}
		let (command_target, command_location) =
			overrides(&command.permissions, &member.roles, guild, target_channel);
		command_target.unwrap_or(allowed) && command_location.or(app_location).unwrap_or(true)
	}
	pub fn can_request_application_commands(&self, channel: Id) -> bool {
		self.auth == AuthState::Authenticated
			&& self.gateway_connected
			&& self.freshness != Freshness::Unavailable
			&& self.selected == Some(channel)
			&& self.can_compose(channel)
			&& self.channel(channel).is_some_and(|c| {
				c.supports_text()
					&& if c.guild.is_some() {
						// Guild-installed commands need USE_APPLICATION_COMMANDS; commands
						// from the reader's own apps need USE_EXTERNAL_APPS. Either admits
						// the conversation to the Apps menus.
						self.permission(channel, model::permissions::USE_APPLICATION_COMMANDS)
							== Some(true)
							|| self.permission(channel, model::permissions::USE_EXTERNAL_APPS)
								== Some(true)
					} else {
						// A one-to-one DM (with or without a bot) or a group DM.
						matches!(c.kind, 1 | 3)
					}
			})
	}
	/// The index shared by every channel of a guild; bot DMs have their own.
	pub fn application_command_scope(&self, channel: Id) -> Option<Id> {
		self.channel(channel).map(|c| c.guild.unwrap_or(channel))
	}
	/// The guild/channel index covers this channel (loaded, loading or failed).
	pub fn application_commands_cover(&self, channel: Id) -> bool {
		let scope = self.application_command_scope(channel);
		scope.is_some() && self.application_commands.scope == scope
	}
	/// A cheap change token for the visible command catalogs.
	pub fn application_command_stamp(&self, channel: Id) -> (u64, u64, bool, usize) {
		(
			self.application_commands.request,
			self.user_application_commands.request,
			self.application_commands_loading(channel),
			self.application_commands.commands.len()
				+ self.user_application_commands.commands.len(),
		)
	}
	/// Every command from the guild/channel and account indexes, the guild copy winning
	/// on a shared id. Only loaded, healthy indexes contribute.
	pub fn application_command_catalog(&self, channel: Id) -> Vec<&schema::Command> {
		let mut commands = Vec::new();
		if self.application_commands_cover(channel)
			&& !self.application_commands.loading
			&& self.application_commands.error.is_none()
		{
			commands.extend(self.application_commands.commands.iter());
		}
		if self.user_application_commands.loaded_at.is_some()
			&& !self.user_application_commands.loading
			&& self.user_application_commands.error.is_none()
		{
			let ids: std::collections::BTreeSet<Id> =
				commands.iter().map(|command| command.id).collect();
			commands.extend(
				self.user_application_commands
					.commands
					.iter()
					.filter(|command| !ids.contains(&command.id)),
			);
		}
		commands
	}
	/// Whether any applicable index is still loading (or not requested yet).
	pub fn application_commands_loading(&self, channel: Id) -> bool {
		if !self.can_request_application_commands(channel) {
			return false;
		}
		(self.guild_catalog_applicable(channel)
			&& (self.application_commands.loading || self.application_commands.loaded_at.is_none()))
			|| (self.user_catalog_applicable(channel)
				&& (self.user_application_commands.loading
					|| self.user_application_commands.loaded_at.is_none()))
	}
	/// The first failure to show when no applicable index loaded successfully.
	pub fn application_commands_error(&self, channel: Id) -> Option<&'static str> {
		if !self.can_request_application_commands(channel) {
			return None;
		}
		let guild_ready = self.guild_catalog_applicable(channel)
			&& self.application_commands.loaded_at.is_some()
			&& self.application_commands.error.is_none();
		let user_ready = self.user_catalog_applicable(channel)
			&& self.user_application_commands.loaded_at.is_some()
			&& self.user_application_commands.error.is_none();
		if guild_ready || user_ready {
			return None;
		}
		self.guild_catalog_applicable(channel)
			.then_some(self.application_commands.error)
			.flatten()
			.or_else(|| {
				self.user_catalog_applicable(channel)
					.then_some(self.user_application_commands.error)
					.flatten()
			})
	}
	pub fn request_application_commands(&mut self, channel: Id, refresh: bool) -> Vec<Command> {
		let mut commands = Vec::with_capacity(2);
		if !self.can_request_application_commands(channel) {
			return commands;
		}
		let Some(guild) = self.channel(channel).map(|c| c.guild) else {
			return commands;
		};
		let context = self.application_command_context(channel).unwrap_or(0);
		let scope = self.application_command_scope(channel);
		if self.guild_catalog_applicable(channel) {
			let catalog = &self.application_commands;
			let covered = self.application_commands_cover(channel);
			let due = !covered || (!catalog.loading && (refresh || catalog.stale()));
			if due {
				let catalog = &mut self.application_commands;
				catalog.clear();
				catalog.scope = scope;
				catalog.loading = true;
				commands.push(Command::ApplicationCommands {
					channel,
					guild,
					context,
					request: catalog.request,
				});
			}
		}
		if self.user_catalog_applicable(channel) {
			let catalog = &self.user_application_commands;
			// The account index is shared by every conversation, so a channel switch
			// within one guild or between DMs must not refetch it.
			let due = !catalog.loading && (refresh || catalog.stale());
			if due {
				let catalog = &mut self.user_application_commands;
				catalog.clear();
				catalog.loading = true;
				commands.push(Command::UserApplicationCommands {
					request: catalog.request,
				});
			}
		}
		commands
	}
	pub fn apply_application_commands(
		&mut self,
		channel: Id,
		request: u64,
		result: Result<Vec<schema::Command>, Failure>,
	) {
		// The reply may land after a switch to a sibling channel; the guild index still applies.
		if self.auth != AuthState::Authenticated
			|| !self.application_commands_cover(channel)
			|| self.application_commands.request != request
			|| !self.application_commands.loading
		{
			return;
		}
		self.application_commands.loading = false;
		match result {
			Ok(mut commands) => {
				let guild = self.channel(channel).and_then(|c| c.guild);
				let context = self.application_command_context(channel).unwrap_or(0);
				// A command scoped to another guild or context is simply absent here; it must
				// not invalidate the rest of the index.
				commands.retain(|command| {
					!(command.guild_id.is_some() && command.guild_id != guild
						|| command
							.contexts
							.as_ref()
							.is_some_and(|contexts| !contexts.contains(&context)))
				});
				commands.shrink_to_fit();
				if !schema::valid_catalog(&commands)
					|| schema::catalog_bytes(&commands)
						+ (commands.capacity() - commands.len()) * size_of::<schema::Command>()
						> schema::MAX_CATALOG_BYTES
				{
					self.application_commands.error =
						Some("Application command list is invalid or exceeds its limits");
				} else {
					self.application_commands.commands = commands;
					self.application_commands.error = None;
				}
			}
			Err(failure) => {
				self.application_commands.error = Some(failure.label());
				if failure.ends_session() {
					self.fail(failure);
				}
			}
		}
		self.application_commands.loaded_at = Some(Instant::now());
		self.revision = self.revision.wrapping_add(1);
	}
	/// Applies the account's own user-install index. Bounded like the guild index; a
	/// failure here never hides the guild/channel commands.
	pub fn apply_user_application_commands(
		&mut self,
		request: u64,
		result: Result<Vec<schema::Command>, Failure>,
	) {
		if self.auth != AuthState::Authenticated
			|| self.user_application_commands.request != request
			|| !self.user_application_commands.loading
		{
			return;
		}
		self.user_application_commands.loading = false;
		match result {
			Ok(mut commands) => {
				commands.retain(|command| command.user_installed && command.guild_id.is_none());
				commands.shrink_to_fit();
				if !schema::valid_catalog(&commands)
					|| schema::catalog_bytes(&commands)
						+ (commands.capacity() - commands.len()) * size_of::<schema::Command>()
						> schema::MAX_CATALOG_BYTES
				{
					self.user_application_commands.error =
						Some("Application command list is invalid or exceeds its limits");
				} else {
					self.user_application_commands.commands = commands;
					self.user_application_commands.error = None;
				}
			}
			Err(failure) => {
				self.user_application_commands.error = Some(failure.label());
				if failure.ends_session() {
					self.fail(failure);
				}
			}
		}
		self.user_application_commands.loaded_at = Some(Instant::now());
		self.revision = self.revision.wrapping_add(1);
	}
	pub fn prepare_application_command(
		&mut self,
		command_id: Id,
		path: &[String],
		values: &[(String, String)],
	) -> Result<Command, &'static str> {
		let channel = self.selected.ok_or("Choose a conversation first")?;
		if !self.can_request_application_commands(channel) || !self.interactions_allowed() {
			return Err("Application commands are unavailable in this conversation");
		}
		if self.interactions.busy() || self.interactions.modal.is_some() {
			return Err("Finish the current application interaction first");
		}
		let command = self
			.application_command_catalog(channel)
			.into_iter()
			.find(|c| c.id == command_id)
			.cloned()
			.ok_or("This command is no longer available")?;
		if !self.can_use_application_command(channel, &command) {
			return Err("You don't have permission to use this command here");
		}
		let guild = self.channel(channel).and_then(|c| c.guild);
		let invocation = command.invocation(path, values)?;
		for option in command.options_at(path)?.iter().filter(|o| o.kind == 7) {
			if let Some((_, value)) = values
				.iter()
				.find(|(name, value)| *name == option.name && !value.is_empty())
			{
				let id = value
					.parse::<Id>()
					.map_err(|_| "Enter a channel identifier")?;
				if !self.channel(id).is_some_and(|c| {
					c.guild == guild
						&& self.can_view(id)
						&& (option.channel_types.is_empty()
							|| option.channel_types.contains(&c.kind))
				}) {
					return Err("Choose an accessible channel of the requested type");
				}
			}
		}
		let application = command.application_id;
		self.begin_interaction(
			application,
			None,
			0,
			interactions::Data::ApplicationCommand {
				invocation: Box::new(invocation),
			},
		)
		.ok_or("Application interaction could not be started")
	}
	/// The usable commands of one kind (1 chat input, 2 user, 3 message) for `channel`,
	/// merged from the guild/channel and account indexes.
	pub fn application_commands_of(&self, channel: Id, kind: u8) -> Vec<&schema::Command> {
		self.application_command_catalog(channel)
			.into_iter()
			.filter(|command| {
				command.kind == kind && self.can_use_application_command(channel, command)
			})
			.collect()
	}
	/// Runs an app's MESSAGE command against a message of the open conversation.
	pub fn prepare_message_command(
		&mut self,
		command_id: Id,
		message: Id,
	) -> Result<Command, &'static str> {
		if message.0 == 0 {
			return Err("This message is invalid");
		}
		let channel = self.selected.ok_or("Choose a conversation first")?;
		let live = self
			.timeline
			.get(message)
			.is_some_and(|source| source.channel == channel && !source.forwarded);
		let private = self
			.interactions
			.ephemeral
			.iter()
			.any(|source| source.id == message && source.channel == channel);
		if !live && !private {
			return Err("Apps are unavailable for this message");
		}
		if !self.can_view(channel) {
			return Err("You can't view this conversation");
		}
		self.prepare_target_command(command_id, Some(message), 3)
	}
	/// Runs an app's USER command against a user from the open conversation.
	pub fn prepare_user_command(
		&mut self,
		command_id: Id,
		user: Id,
	) -> Result<Command, &'static str> {
		if user.0 == 0 {
			return Err("This user is invalid");
		}
		self.prepare_target_command(command_id, Some(user), 2)
	}
	/// Shared admission for context-menu commands; the target is sent as `target_id`.
	fn prepare_target_command(
		&mut self,
		command_id: Id,
		target: Option<Id>,
		kind: u8,
	) -> Result<Command, &'static str> {
		let channel = self.selected.ok_or("Choose a conversation first")?;
		if !self.can_request_application_commands(channel) || !self.interactions_allowed() {
			return Err("Application commands are unavailable in this conversation");
		}
		if self.interactions.busy() || self.interactions.modal.is_some() {
			return Err("Finish the current application interaction first");
		}
		let command = self
			.application_command_catalog(channel)
			.into_iter()
			.find(|command| command.id == command_id && command.kind == kind)
			.cloned()
			.ok_or("This command is no longer available")?;
		if !self.can_use_application_command(channel, &command) {
			return Err("You don't have permission to use this command here");
		}
		let invocation = schema::Invocation {
			command,
			options: Vec::new(),
			target,
		};
		if !invocation.valid() {
			return Err("Command submission exceeds its limits");
		}
		let application = invocation.command.application_id;
		self.begin_interaction(
			application,
			None,
			0,
			interactions::Data::ApplicationCommand {
				invocation: Box::new(invocation),
			},
		)
		.ok_or("Application interaction could not be started")
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{Envelope, Event};
	use model::{AccountKind, Channel, User};
	fn bot_state() -> State {
		let bot = User {
			id: Id(3),
			name: "Synthetic app".into(),
			kind: AccountKind::Bot,
			webhook: false,
			avatar: None,
			discriminator: 0,
			username: None,
			primary_guild: None,
			cosmetics: None,
		};
		State {
			auth: AuthState::Authenticated,
			gateway_connected: true,
			freshness: Freshness::Fresh,
			selected: Some(Id(2)),
			channels: vec![Channel {
				topic: String::new(),
				nsfw: false,
				user_limit: None,
				bitrate: None,
				slowmode: 0,
				id: Id(2),
				guild: None,
				name: "Synthetic bot DM".into(),
				kind: 1,
				recipients: vec![bot],
				icon: None,
				last_message: None,
				parent_id: None,
				position: 0,
				member_list_id: None,
				tags: None,
				message_count: None,
			}],
			..State::default()
		}
	}
	fn command() -> schema::Command {
		schema::Command {
			id: Id(4),
			version: Id(5),
			application_id: Id(3),
			guild_id: None,
			kind: 1,
			name: "sample".into(),
			description: "Synthetic command".into(),
			application_name: "Synthetic app".into(),
			application_icon: None,
			default_member_permissions: None,
			permissions: Default::default(),
			application_permissions: Default::default(),
			user_installed: false,
			contexts: Some(vec![1]),
			integration_types: None,
			options: vec![schema::CommandOption {
				kind: 1,
				name: "run".into(),
				description: "Run sample".into(),
				options: vec![
					schema::CommandOption {
						kind: 4,
						name: "count".into(),
						description: "A bounded count".into(),
						required: true,
						min_value: Some(1.0),
						max_value: Some(3.0),
						choices: vec![schema::Choice {
							name: "Two".into(),
							value: schema::Value::Integer(2),
						}],
						..Default::default()
					},
					schema::CommandOption {
						kind: 11,
						name: "file".into(),
						description: "An unsupported attachment".into(),
						..Default::default()
					},
				],
				..Default::default()
			}],
		}
	}
	#[test]
	fn command_permissions_filter_defaults_overrides_threads_and_submission() {
		{
			use model::permissions as p;
			let mut state = bot_state();
			state.user = Some(state.channels[0].recipients[0].clone());
			state.channels[0].guild = Some(Id(10));
			state.channels[0].kind = 0;
			state.guilds.push(model::Guild {
				banner: None,
				default_message_notifications: None,
				id: Id(10),
				name: "Synthetic guild".into(),
				icon: None,
				emojis: None,
				stickers: None,
			});
			let role = |id, bits| p::Role {
				id: Id(id),
				bits,
				name: "Synthetic role".into(),
				color: 0,
				secondary_color: None,
				tertiary_color: None,
				position: 0,
				hoist: false,
				managed: false,
			};
			state
				.permissions
				.replace(p::Snapshot {
					guilds: vec![p::Guild {
						id: Id(10),
						owner: Some(Id(99)),
						roles: Some(vec![
							role(10, p::VIEW_CHANNEL | p::USE_APPLICATION_COMMANDS),
							role(11, 0),
							role(12, 0),
						]),
						member: Some(p::Member {
							roles: vec![Id(11), Id(12)],
							timeout_until: None,
						}),
					}],
					channels: vec![p::Channel {
						id: Id(2),
						guild: Id(10),
						overwrites: Some(vec![]),
					}],
				})
				.unwrap();
			let mut command = command();
			command.contexts = None;
			assert!(!state.can_use_application_command(Id(2), &command));
			assert!(!state.can_compose(Id(2)));
			state
				.update_permissions(crate::permissions::Event::Role {
					guild: Id(10),
					role: role(
						10,
						p::VIEW_CHANNEL
							| p::USE_APPLICATION_COMMANDS
							| p::SEND_MESSAGES
							| p::SEND_MESSAGES_IN_THREADS,
					),
				})
				.unwrap();
			assert!(state.can_use_application_command(Id(2), &command));
			command.default_member_permissions = Some(p::KICK_MEMBERS);
			assert!(!state.can_use_application_command(Id(2), &command));
			command.default_member_permissions =
				Some(p::VIEW_CHANNEL | p::USE_APPLICATION_COMMANDS);
			assert!(state.can_use_application_command(Id(2), &command));
			command.default_member_permissions = Some(0);
			command.application_permissions.user = Some(true);
			assert!(
				!state.can_use_application_command(Id(2), &command),
				"app-wide allow must preserve command defaults"
			);
			command.permissions.roles.insert(Id(10), true);
			assert!(state.can_use_application_command(Id(2), &command));
			command.permissions.roles.insert(Id(11), false);
			assert!(
				!state.can_use_application_command(Id(2), &command),
				"member role overrides everyone"
			);
			command.permissions.roles.insert(Id(12), true);
			assert!(
				state.can_use_application_command(Id(2), &command),
				"allow wins between matched roles"
			);
			command.permissions.user = Some(false);
			assert!(
				!state.can_use_application_command(Id(2), &command),
				"current user overrides roles"
			);
			command.permissions.user = Some(true);
			command.application_permissions.user = Some(false);
			assert!(
				state.can_use_application_command(Id(2), &command),
				"command-specific allow overrides app denial"
			);
			command
				.application_permissions
				.channels
				.insert(Id(9), false);
			assert!(
				!state.can_use_application_command(Id(2), &command),
				"a user allow does not override a channel denial"
			);
			command.application_permissions.channels.insert(Id(2), true);
			assert!(
				state.can_use_application_command(Id(2), &command),
				"specific channel overrides all channels"
			);
			command.permissions.channels.insert(Id(9), false);
			assert!(
				!state.can_use_application_command(Id(2), &command),
				"command channel layer replaces app channel layer"
			);
			command.permissions.channels.insert(Id(2), true);
			assert!(state.can_use_application_command(Id(2), &command));
			let mut thread = state.channels[0].clone();
			thread.id = Id(21);
			thread.kind = 11;
			thread.parent_id = Some(Id(2));
			state.channels.push(thread);
			state.selected = Some(Id(21));
			command.permissions.channels.insert(Id(21), false);
			assert!(
				state.can_use_application_command(Id(21), &command),
				"thread uses parent rules"
			);
			command.permissions.channels.insert(Id(2), false);
			assert!(!state.can_use_application_command(Id(21), &command));
			state.selected = Some(Id(2));
			state.application_commands.scope = Some(Id(10));
			state.application_commands.commands = vec![command.clone()];
			assert!(
				state
					.prepare_application_command(
						command.id,
						&["run".into()],
						&[("count".into(), "2".into())]
					)
					.is_err()
			);
			assert!(
				!state.interactions.busy(),
				"permission denial must not queue an interaction"
			);
			state
				.update_permissions(crate::permissions::Event::Role {
					guild: Id(10),
					role: role(12, p::ADMINISTRATOR),
				})
				.unwrap();
			assert!(
				state.can_use_application_command(Id(2), &command),
				"administrator bypasses command restrictions"
			);
			state
				.update_permissions(crate::permissions::Event::Role {
					guild: Id(10),
					role: role(12, 0),
				})
				.unwrap();
			state
				.update_permissions(crate::permissions::Event::Member {
					guild: Id(10),
					roles: model::Patch::Null,
					timeout_until: model::Patch::Absent,
				})
				.unwrap();
			assert!(
				!state.can_use_application_command(Id(2), &command),
				"unknown member metadata is not a grant"
			);
			state
				.update_permissions(crate::permissions::Event::Owner {
					guild: Id(10),
					owner: model::Patch::Value(Id(3)),
				})
				.unwrap();
			assert!(
				state.can_use_application_command(Id(2), &command),
				"owner bypasses defaults and explicit denials"
			);
			let dm = bot_state();
			assert!(
				dm.can_use_application_command(Id(2), &command),
				"guild restrictions do not restrict a supported bot DM"
			);
		}
		{
			let mut state = bot_state();
			let requests = state.request_application_commands(Id(2), false);
			let (channel, request) = requests
				.iter()
				.find_map(|command| match command {
					Command::ApplicationCommands {
						channel, request, ..
					} => Some((*channel, *request)),
					_ => None,
				})
				.expect("guild/bot-DM index request");
			let apply = |state: &mut State, generation, request, commands| {
				state.apply(Envelope {
					generation,
					event: Event::ApplicationCommands {
						channel,
						request,
						result: Ok(commands),
					},
				})
			};
			let generation = state.generation;
			apply(&mut state, generation + 1, request, vec![command()]);
			apply(&mut state, generation, request + 1, vec![command()]);
			assert!(state.application_commands.commands.is_empty());
			apply(&mut state, generation, request, vec![command()]);
			assert_eq!(state.application_commands.commands.len(), 1);
			let mut required_text = command();
			required_text.options = vec![schema::CommandOption {
				kind: 3,
				name: "text".into(),
				description: "Required text without an explicit length limit".into(),
				required: true,
				..Default::default()
			}];
			state.application_commands.commands[0] = required_text.clone();
			assert!(
				state
					.prepare_application_command(Id(4), &[], &[("text".into(), String::new())])
					.is_err()
			);
			assert!(!state.interactions.busy());
			assert!(
				!schema::Invocation {
					command: required_text,
					options: vec![schema::Argument {
						kind: 3,
						name: "text".into(),
						value: Some(schema::Value::String(String::new())),
						options: Vec::new(),
					}],
					target: None,
				}
				.valid()
			);
			state.application_commands.commands[0] = command();
			let path = vec!["run".into()];
			for values in [
				vec![],
				vec![("count".into(), "4".into())],
				vec![("count".into(), "1".into())],
				vec![("count".into(), "2".into()), ("count".into(), "2".into())],
				vec![("count".into(), "2".into()), ("file".into(), "123".into())],
			] {
				assert!(
					state
						.prepare_application_command(Id(4), &path, &values)
						.is_err()
				);
				assert!(!state.interactions.busy());
			}
			state.drafts.insert(channel, "Keep this draft".into());
			let Command::Interaction(request) = state
				.prepare_application_command(
					Id(4),
					&path,
					&[("count".into(), "2".into()), ("file".into(), String::new())],
				)
				.unwrap()
			else {
				panic!()
			};
			assert!(request.valid());
			assert!(request.message_id.is_none());
			assert_eq!(state.drafts[&channel], "Keep this draft");
			assert!(state.interactions.busy());
			let interactions::Data::ApplicationCommand { invocation } = request.data else {
				panic!()
			};
			assert_eq!(
				invocation.options[0].options[0].value,
				Some(schema::Value::Integer(2))
			);
			state.open_home();
			assert!(state.application_commands.commands.is_empty());
			apply(&mut state, generation, request.request, vec![command()]);
			assert!(state.application_commands.commands.is_empty());
			state.selected = Some(channel);
			state.interactions.reset();
			assert!(!state.request_application_commands(channel, true).is_empty());
			state.apply(Envelope {
				generation,
				event: Event::Disconnected,
			});
			assert!(
				!state.application_commands.loading && state.application_commands.scope.is_none()
			);
		}
	}
	#[test]
	fn guild_index_survives_sibling_channels_and_access_events() {
		let mut state = bot_state();
		state.user = Some(state.channels[0].recipients[0].clone());
		state.channels[0].guild = Some(Id(10));
		state.channels[0].kind = 0;
		let mut sibling = state.channels[0].clone();
		sibling.id = Id(3);
		state.channels.push(sibling);
		state.guilds.push(model::Guild {
			banner: None,
			default_message_notifications: None,
			id: Id(10),
			name: "Synthetic guild".into(),
			icon: None,
			emojis: None,
			stickers: None,
		});
		use model::permissions as p;
		state
			.permissions
			.replace(p::Snapshot {
				guilds: vec![p::Guild {
					id: Id(10),
					owner: Some(Id(99)),
					roles: Some(vec![p::Role {
						id: Id(10),
						bits: p::VIEW_CHANNEL | p::USE_APPLICATION_COMMANDS | p::SEND_MESSAGES,
						name: "Synthetic role".into(),
						color: 0,
						secondary_color: None,
						tertiary_color: None,
						position: 0,
						hoist: false,
						managed: false,
					}]),
					member: Some(p::Member {
						roles: vec![],
						timeout_until: None,
					}),
				}],
				channels: [Id(2), Id(3)]
					.into_iter()
					.map(|id| p::Channel {
						id,
						guild: Id(10),
						overwrites: Some(vec![]),
					})
					.collect(),
			})
			.unwrap();
		let requests = state.request_application_commands(Id(2), false);
		let Some(&Command::ApplicationCommands { guild, request, .. }) = requests
			.iter()
			.find(|command| matches!(command, Command::ApplicationCommands { .. }))
		else {
			panic!("guild index request");
		};
		assert_eq!(guild, Some(Id(10)));
		assert!(
			state.request_application_commands(Id(2), false).is_empty(),
			"one request per index while loading"
		);
		state.apply(Envelope {
			generation: state.generation,
			event: Event::Permissions(crate::permissions::Event::Member {
				guild: Id(10),
				roles: model::Patch::Value(vec![]),
				timeout_until: model::Patch::Absent,
			}),
		});
		assert!(
			state.application_commands.loading,
			"member updates must not restart the index request"
		);
		state.select(Id(3));
		let mut command = command();
		command.contexts = None;
		command.guild_id = Some(Id(10));
		state.apply_application_commands(Id(2), request, Ok(vec![command]));
		assert_eq!(state.application_commands.commands.len(), 1);
		assert!(state.application_commands_cover(Id(3)));
		assert!(
			state.request_application_commands(Id(3), false).is_empty(),
			"sibling channels share the guild index"
		);
		assert!(
			state
				.request_application_commands(Id(3), true)
				.iter()
				.any(|command| matches!(command, Command::ApplicationCommands { .. }))
		);
	}
	#[test]
	fn guild_index_drops_mismatched_commands_but_keeps_the_rest() {
		let mut state = bot_state();
		state.user = Some(state.channels[0].recipients[0].clone());
		state.channels[0].guild = Some(Id(10));
		state.channels[0].kind = 0;
		state.guilds.push(model::Guild {
			banner: None,
			default_message_notifications: None,
			id: Id(10),
			name: "Synthetic guild".into(),
			icon: None,
			emojis: None,
			stickers: None,
		});
		use model::permissions as p;
		state
			.permissions
			.replace(p::Snapshot {
				guilds: vec![p::Guild {
					id: Id(10),
					owner: Some(Id(99)),
					roles: Some(vec![p::Role {
						id: Id(10),
						bits: p::VIEW_CHANNEL | p::USE_APPLICATION_COMMANDS | p::SEND_MESSAGES,
						name: "Synthetic role".into(),
						color: 0,
						secondary_color: None,
						tertiary_color: None,
						position: 0,
						hoist: false,
						managed: false,
					}]),
					member: Some(p::Member {
						roles: vec![],
						timeout_until: None,
					}),
				}],
				channels: [Id(2)]
					.into_iter()
					.map(|id| p::Channel {
						id,
						guild: Id(10),
						overwrites: Some(vec![]),
					})
					.collect(),
			})
			.unwrap();
		let requests = state.request_application_commands(Id(2), false);
		let Some(&Command::ApplicationCommands { request, .. }) = requests
			.iter()
			.find(|command| matches!(command, Command::ApplicationCommands { .. }))
		else {
			panic!("guild index request");
		};
		let mut good = command();
		good.contexts = None;
		let mut dm_only = command();
		dm_only.id = Id(6);
		dm_only.contexts = Some(vec![1]);
		let mut other_guild = command();
		other_guild.id = Id(7);
		other_guild.guild_id = Some(Id(11));
		other_guild.contexts = None;
		state.apply_application_commands(
			Id(2),
			request,
			Ok(vec![good.clone(), dm_only, other_guild]),
		);
		assert_eq!(state.application_commands.error, None);
		assert_eq!(state.application_commands.commands, vec![good]);

		let requests = state.request_application_commands(Id(2), true);
		let Some(&Command::ApplicationCommands { request, .. }) = requests
			.iter()
			.find(|command| matches!(command, Command::ApplicationCommands { .. }))
		else {
			panic!("guild index refresh");
		};
		let mut duplicate = command();
		duplicate.contexts = None;
		state.apply_application_commands(Id(2), request, Ok(vec![duplicate.clone(), duplicate]));
		assert_eq!(
			state.application_commands.error,
			Some("Application command list is invalid or exceeds its limits")
		);
		assert!(state.application_commands.commands.is_empty());
	}

	fn user_command(id: u64, name: &str, contexts: Option<Vec<u8>>) -> schema::Command {
		let mut command = command();
		command.id = Id(id);
		command.application_id = Id(id + 100);
		command.name = name.into();
		command.description = "Synthetic user command".into();
		command.contexts = contexts;
		command.application_name = "Synthetic user app".into();
		command.user_installed = true;
		command
	}

	fn guild_state(bits: u128) -> State {
		let mut state = bot_state();
		state.user = Some(state.channels[0].recipients[0].clone());
		state.channels[0].guild = Some(Id(10));
		state.channels[0].kind = 0;
		state.channels[0].recipients.clear();
		state.guilds.push(model::Guild {
			banner: None,
			default_message_notifications: None,
			id: Id(10),
			name: "Synthetic guild".into(),
			icon: None,
			emojis: None,
			stickers: None,
		});
		use model::permissions as p;
		state
			.permissions
			.replace(p::Snapshot {
				guilds: vec![p::Guild {
					id: Id(10),
					owner: Some(Id(99)),
					roles: Some(vec![p::Role {
						id: Id(10),
						bits: bits | p::VIEW_CHANNEL | p::SEND_MESSAGES,
						name: "Synthetic role".into(),
						color: 0,
						secondary_color: None,
						tertiary_color: None,
						position: 0,
						hoist: false,
						managed: false,
					}]),
					member: Some(p::Member {
						roles: vec![],
						timeout_until: None,
					}),
				}],
				channels: vec![p::Channel {
					id: Id(2),
					guild: Id(10),
					overwrites: Some(vec![]),
				}],
			})
			.unwrap();
		state
	}

	fn requests(state: &mut State, channel: Id, refresh: bool) -> (u64, u64) {
		let commands = state.request_application_commands(channel, refresh);
		let guild = commands
			.iter()
			.find_map(|command| match command {
				Command::ApplicationCommands { request, .. } => Some(*request),
				_ => None,
			})
			.expect("guild request");
		let user = commands
			.iter()
			.find_map(|command| match command {
				Command::UserApplicationCommands { request } => Some(*request),
				_ => None,
			})
			.expect("user request");
		(guild, user)
	}

	#[test]
	fn user_index_merges_and_the_guild_copy_wins_duplicate_ids() {
		use model::permissions as p;
		let mut state = guild_state(p::USE_APPLICATION_COMMANDS | p::USE_EXTERNAL_APPS);
		let (guild_request, user_request) = requests(&mut state, Id(2), false);
		let mut guild_copy = user_command(4, "shared", Some(vec![0]));
		guild_copy.user_installed = false;
		guild_copy.guild_id = Some(Id(10));
		guild_copy.application_name = "Guild copy".into();
		state.apply_application_commands(Id(2), guild_request, Ok(vec![guild_copy]));
		let mut duplicate = user_command(4, "shared", Some(vec![0]));
		duplicate.application_name = "User copy".into();
		state.apply_user_application_commands(
			user_request,
			Ok(vec![duplicate, user_command(5, "only-user", Some(vec![0]))]),
		);
		let commands = state.application_commands_of(Id(2), 1);
		assert_eq!(commands.len(), 2);
		let shared = commands
			.iter()
			.find(|command| command.id == Id(4))
			.expect("shared id");
		assert_eq!(shared.application_name, "Guild copy");
		assert!(
			state.request_application_commands(Id(2), false).is_empty(),
			"the account index is not refetched on a channel switch"
		);
	}

	#[test]
	fn context_selects_guild_bot_dm_and_private_channel_commands() {
		use model::permissions as p;
		let mut state = guild_state(p::USE_APPLICATION_COMMANDS | p::USE_EXTERNAL_APPS);
		let mut group = state.channels[0].clone();
		group.id = Id(21);
		group.guild = None;
		group.kind = 3;
		group.recipients.clear();
		state.channels.push(group);
		let mut bot_dm = state.channels[0].clone();
		bot_dm.id = Id(22);
		bot_dm.guild = None;
		bot_dm.kind = 1;
		bot_dm.recipients = vec![User {
			id: Id(3),
			name: "Synthetic app".into(),
			kind: AccountKind::Bot,
			webhook: false,
			avatar: None,
			discriminator: 0,
			username: None,
			primary_guild: None,
			cosmetics: None,
		}];
		state.channels.push(bot_dm);
		let guild_only = user_command(50, "guild-only", Some(vec![0]));
		let bot_only = user_command(51, "bot-only", Some(vec![1]));
		let private = user_command(52, "private", Some(vec![2]));
		let guild_and_private = user_command(53, "both", Some(vec![0, 2]));
		assert_eq!(state.application_command_context(Id(2)), Some(0));
		assert_eq!(state.application_command_context(Id(22)), Some(1));
		assert_eq!(state.application_command_context(Id(21)), Some(2));
		for (channel, allowed) in [
			(Id(2), [true, false, false, true]),
			(Id(22), [false, true, false, false]),
			(Id(21), [false, false, true, true]),
		] {
			state.selected = Some(channel);
			assert!(
				state.can_request_application_commands(channel),
				"Apps must be available in {channel}"
			);
			for (command, expected) in [
				(&guild_only, allowed[0]),
				(&bot_only, allowed[1]),
				(&private, allowed[2]),
				(&guild_and_private, allowed[3]),
			] {
				assert_eq!(
					state.can_use_application_command(channel, command),
					expected,
					"{} in {channel}",
					command.name
				);
			}
		}
	}

	#[test]
	fn user_installed_commands_in_a_guild_need_external_apps() {
		use model::permissions as p;
		let mut state = guild_state(p::USE_APPLICATION_COMMANDS);
		let user = user_command(60, "user-app", Some(vec![0]));
		assert!(!state.can_use_application_command(Id(2), &user));
		let mut guild = user_command(61, "guild-app", None);
		guild.user_installed = false;
		guild.guild_id = Some(Id(10));
		assert!(
			state.can_use_application_command(Id(2), &guild),
			"guild commands only need USE_APPLICATION_COMMANDS"
		);
		let role = |bits| p::Role {
			id: Id(10),
			bits,
			name: "Synthetic role".into(),
			color: 0,
			secondary_color: None,
			tertiary_color: None,
			position: 0,
			hoist: false,
			managed: false,
		};
		state
			.update_permissions(crate::permissions::Event::Role {
				guild: Id(10),
				role: role(
					p::VIEW_CHANNEL
						| p::SEND_MESSAGES
						| p::USE_APPLICATION_COMMANDS
						| p::USE_EXTERNAL_APPS,
				),
			})
			.unwrap();
		assert!(
			state.can_use_application_command(Id(2), &user),
			"USE_EXTERNAL_APPS admits account apps in a server"
		);

		let mut external_only = guild_state(p::USE_EXTERNAL_APPS);
		let account = user_command(62, "account-app", Some(vec![0]));
		let mut server = user_command(63, "server-app", None);
		server.user_installed = false;
		server.guild_id = Some(Id(10));
		assert!(external_only.can_use_application_command(Id(2), &account));
		assert!(
			!external_only.can_use_application_command(Id(2), &server),
			"guild-installed commands still need USE_APPLICATION_COMMANDS"
		);
		let requested = external_only.request_application_commands(Id(2), false);
		assert!(
			requested
				.iter()
				.all(|command| matches!(command, Command::UserApplicationCommands { .. })),
			"without USE_APPLICATION_COMMANDS only the account index is fetched"
		);
	}

	#[test]
	fn user_installed_context_command_submits_without_a_guild() {
		let mut state = bot_state();
		state.channels[0].kind = 3;
		state.channels[0].recipients.clear();
		let requests = state.request_application_commands(Id(2), false);
		let user_request = requests
			.iter()
			.find_map(|command| match command {
				Command::UserApplicationCommands { request } => Some(*request),
				_ => None,
			})
			.expect("account index request");
		assert!(
			!requests
				.iter()
				.any(|command| matches!(command, Command::ApplicationCommands { .. })),
			"a group DM has no guild/channel index"
		);
		let mut inspect = user_command(80, "inspect-user", Some(vec![2]));
		inspect.kind = 2;
		inspect.options.clear();
		state.apply_user_application_commands(user_request, Ok(vec![inspect]));
		let Command::Interaction(request) = state
			.prepare_user_command(Id(80), Id(55))
			.expect("user command submission")
		else {
			panic!("interaction command");
		};
		assert_eq!(request.guild_id, None);
		assert_eq!(request.channel_id, Id(2));
		assert_eq!(request.application_id, Id(180));
		let interactions::Data::ApplicationCommand { invocation } = request.data else {
			panic!("application command data");
		};
		assert_eq!(invocation.command.id, Id(80));
		assert_eq!(invocation.command.version, Id(5));
		assert_eq!(invocation.command.application_id, Id(180));
		assert_eq!(invocation.target, Some(Id(55)));
	}

	#[test]
	fn one_command_index_failure_leaves_the_other_usable() {
		use model::permissions as p;
		let mut state = guild_state(p::USE_APPLICATION_COMMANDS | p::USE_EXTERNAL_APPS);
		let (guild_request, user_request) = requests(&mut state, Id(2), false);
		state.apply_application_commands(
			Id(2),
			guild_request,
			Err(Failure::ProtocolAt("guild index failed")),
		);
		state.apply_user_application_commands(
			user_request,
			Ok(vec![user_command(70, "user-app", Some(vec![0]))]),
		);
		assert_eq!(
			state
				.application_commands_of(Id(2), 1)
				.iter()
				.map(|command| command.id)
				.collect::<Vec<_>>(),
			vec![Id(70)]
		);
		assert!(
			state.application_commands_error(Id(2)).is_none(),
			"a working index hides the other's failure"
		);

		let (guild_request, user_request) = requests(&mut state, Id(2), true);
		let mut guild = user_command(71, "guild-app", None);
		guild.user_installed = false;
		guild.guild_id = Some(Id(10));
		state.apply_application_commands(Id(2), guild_request, Ok(vec![guild]));
		state.apply_user_application_commands(
			user_request,
			Err(Failure::ProtocolAt("user index failed")),
		);
		assert_eq!(
			state
				.application_commands_of(Id(2), 1)
				.iter()
				.map(|command| command.id)
				.collect::<Vec<_>>(),
			vec![Id(71)]
		);
		assert!(
			state.application_commands_error(Id(2)).is_none(),
			"the guild index still serves commands"
		);
	}
}
