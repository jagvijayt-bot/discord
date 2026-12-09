//! Unofficial account command indexes; JSON schemas become bounded typed commands.
//! Reference: discord.py-self http.py application_command_index and commands.py.
use crate::{DecodeError, permissions::List};
use model::{
	Id,
	application_commands::{
		Command, CommandPermissions, MAX_CATALOG_BYTES, MAX_COMMANDS, MAX_PERMISSION_OVERWRITES,
		valid_catalog,
	},
};
use serde::{
	Deserialize, Deserializer,
	de::{MapAccess, Visitor},
};
use serde_json::value::RawValue;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Bits(#[serde(deserialize_with = "crate::permissions::bits")] u128);

#[derive(Default, Deserialize)]
struct Permissions {
	#[serde(default)]
	user: Option<bool>,
	#[serde(default, deserialize_with = "permission_map")]
	roles: BTreeMap<Id, bool>,
	#[serde(default, deserialize_with = "permission_map")]
	channels: BTreeMap<Id, bool>,
}
impl Permissions {
	fn checked(self) -> Result<CommandPermissions, DecodeError> {
		let permissions = CommandPermissions {
			user: self.user,
			roles: self.roles,
			channels: self.channels,
		};
		permissions
			.valid()
			.then_some(permissions)
			.ok_or(DecodeError)
	}
}
fn permission_map<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<Id, bool>, D::Error> {
	struct PermissionMap;
	impl<'de> Visitor<'de> for PermissionMap {
		type Value = BTreeMap<Id, bool>;
		fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
			f.write_str("bounded command permission overrides")
		}
		fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
			let mut permissions = BTreeMap::new();
			while let Some((id, allowed)) = map.next_entry()? {
				if permissions.len() == MAX_PERMISSION_OVERWRITES
					|| permissions.insert(id, allowed).is_some()
				{
					return Err(serde::de::Error::custom(
						"Invalid command permission overrides",
					));
				}
			}
			Ok(permissions)
		}
	}
	d.deserialize_map(PermissionMap)
}

#[derive(Deserialize)]
struct Application {
	id: Id,
	name: String,
	#[serde(default)]
	icon: Option<String>,
	#[serde(default)]
	permissions: Option<Permissions>,
}
#[derive(Deserialize)]
struct Index {
	application_commands: List<Box<RawValue>, MAX_COMMANDS>,
	#[serde(default)]
	applications: Option<List<Box<RawValue>, MAX_COMMANDS>>,
}
#[derive(Deserialize)]
struct Header {
	#[serde(rename = "type")]
	kind: u8,
	#[serde(default)]
	guild_id: Option<Id>,
	#[serde(default)]
	contexts: Option<List<u8, 3>>,
	#[serde(default)]
	dm_permission: Option<bool>,
	#[serde(default)]
	nsfw: bool,
	#[serde(default)]
	default_member_permissions: Option<Bits>,
	#[serde(default)]
	permissions: Option<Permissions>,
}

/// One bot's malformed or oversized command (or application row) is skipped rather than
/// rejecting every bot in the channel; the catalog stays within its count and byte bounds.
///
/// `context` is the interaction context the index is fetched for: 0 GUILD, 1 BOT_DM,
/// 2 PRIVATE_CHANNEL. Discord's documented contexts are filtered here.
pub fn decode(bytes: &[u8], guild: Option<Id>, context: u8) -> Result<Vec<Command>, DecodeError> {
	decode_index(bytes, guild, Some(context), false)
}

/// Decodes the account's own user-install command index. This endpoint is unofficial and
/// undocumented; commands keep every context because the account index is shared by guilds
/// and direct messages, and availability is re-checked per conversation afterwards.
pub fn decode_user(bytes: &[u8]) -> Result<Vec<Command>, DecodeError> {
	decode_index(bytes, None, None, true)
}

fn decode_index(
	bytes: &[u8],
	guild: Option<Id>,
	context: Option<u8>,
	user_installed: bool,
) -> Result<Vec<Command>, DecodeError> {
	let index: Index = crate::decode(bytes)?;
	let mut applications = BTreeMap::new();
	// Applications whose rows were invalid: their commands' permissions are unknown, so skip them.
	let mut rejected = std::collections::BTreeSet::new();
	let mut application_bytes = 0;
	for raw in index.applications.unwrap_or_default().0 {
		let Ok(application) = serde_json::from_str::<Application>(raw.get()) else {
			#[derive(Deserialize)]
			struct Row {
				id: Id,
			}
			if let Ok(row) = serde_json::from_str::<Row>(raw.get()) {
				rejected.insert(row.id);
			}
			continue;
		};
		let Ok(permissions) = application.permissions.unwrap_or_default().checked() else {
			rejected.insert(application.id);
			continue;
		};
		let size = application.name.capacity()
			+ application.icon.as_ref().map_or(0, String::capacity)
			+ permissions.bytes()
			+ 512;
		if application.name.is_empty()
			|| application.name.chars().count() > 100
			|| application_bytes + size > MAX_CATALOG_BYTES
			|| applications.contains_key(&application.id)
		{
			rejected.insert(application.id);
			continue;
		}
		application_bytes += size;
		applications.insert(
			application.id,
			(
				application.name,
				application
					.icon
					.filter(|hash| model::valid_avatar_hash(hash)),
				permissions,
			),
		);
	}
	let mut commands = Vec::new();
	let mut ids = std::collections::BTreeSet::new();
	let mut command_bytes = 0;
	for raw in index.application_commands.0 {
		let Ok(header) = serde_json::from_str::<Header>(raw.get()) else {
			continue;
		};
		// Account/channel age eligibility is not represented by this client yet.
		// CHAT_INPUT (1), USER (2) and MESSAGE (3) commands are all usable by this client.
		if !matches!(header.kind, 1..=3)
			|| header.nsfw
			|| header.guild_id.is_some_and(|id| Some(id) != guild)
			|| context.is_some_and(|context| {
				header
					.contexts
					.as_ref()
					.is_some_and(|contexts| !contexts.0.contains(&context))
			})
			|| (context.is_some() && guild.is_none() && header.dm_permission == Some(false))
		{
			continue;
		}
		let Ok(mut command) = serde_json::from_str::<Command>(raw.get()) else {
			continue;
		};
		command.user_installed = user_installed;
		let Ok(permissions) = header.permissions.unwrap_or_default().checked() else {
			continue;
		};
		if rejected.contains(&command.application_id) {
			continue;
		}
		command.default_member_permissions = header.default_member_permissions.map(|bits| bits.0);
		command.permissions = permissions;
		if let Some((name, icon, permissions)) = applications.get(&command.application_id) {
			command.application_name = name.clone();
			command.application_icon = icon.clone();
			command.application_permissions = permissions.clone();
		} else {
			command.application_name = command.application_id.to_string();
		}
		let size = command.bytes();
		if !command.valid() || command_bytes + size > MAX_CATALOG_BYTES || !ids.insert(command.id) {
			continue;
		}
		command_bytes += size;
		commands.push(command);
	}
	// Each kept command passed `valid`, ids are unique and bytes are bounded above.
	debug_assert!(valid_catalog(&commands));
	commands.shrink_to_fit();
	Ok(commands)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn user_index_keeps_every_context_and_marks_account_commands() {
		let bytes = br#"{
			"application_commands":[
				{"id":"1","version":"2","application_id":"3","type":2,"name":"Profile","contexts":[0,1,2]},
				{"id":"4","version":"5","application_id":"3","type":3,"name":"Report","contexts":[2]},
				{"id":"6","version":"7","application_id":"3","type":1,"name":"help","description":"Help","contexts":[0]}
			],
			"applications":[{"id":"3","name":"Synthetic App"}]
		}"#;
		let commands = decode_user(bytes).expect("account index");
		assert_eq!(commands.len(), 3);
		assert!(commands.iter().all(|command| command.user_installed));
		assert_eq!(commands[0].application_name, "Synthetic App");
		// The same index decoded for a guild context still drops non-guild commands.
		let guild = decode(bytes, None, 0).expect("guild context");
		assert_eq!(guild.len(), 2);
		assert!(!guild.iter().any(|command| command.id == Id(4)));
	}
}
