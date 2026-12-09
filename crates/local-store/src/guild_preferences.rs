use super::{LocalStore, Result, StoreError};
use model::{GuildPreferences, Id};
use rusqlite::{OptionalExtension, params};

impl LocalStore {
	pub fn guild_preferences(&self, account: Id) -> Result<GuildPreferences> {
		let value: Option<Option<String>> = self.0.query_row(
			"SELECT CASE WHEN typeof(value)='text' AND length(CAST(value AS BLOB))<=16384 THEN value ELSE NULL END FROM guild_preferences WHERE account=?1",
			[account.to_string()], |row| row.get(0)).optional()?;
		let value = match value {
			None => GuildPreferences::default(),
			Some(None) => return Err(StoreError::Incompatible),
			Some(Some(value)) => serde_json::from_str::<GuildPreferences>(&value)
				.map_err(|_| StoreError::Incompatible)?,
		};
		if !value.is_valid() {
			return Err(StoreError::Incompatible);
		}
		Ok(value)
	}

	pub fn save_guild_preferences(&self, account: Id, value: &GuildPreferences) -> Result<()> {
		if !value.is_valid() {
			return Err(StoreError::Capacity);
		}
		let value = serde_json::to_string(value).map_err(|_| StoreError::Incompatible)?;
		if value.len() > GuildPreferences::MAX_JSON_BYTES {
			return Err(StoreError::Capacity);
		}
		self.0.execute(
			"INSERT INTO guild_preferences(account,value) VALUES(?1,?2) ON CONFLICT(account) DO UPDATE SET value=excluded.value",
			params![account.to_string(), value],
		)?;
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hidden_servers_round_trip_are_bounded_and_cleared_only_for_the_account() {
		let mut store =
			LocalStore::initialize(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
		let mut value = GuildPreferences::default();
		for id in 1..=GuildPreferences::MAX_HIDDEN as u64 {
			assert!(value.set_hidden(Id(id), true));
		}
		assert!(!value.set_hidden(Id(9999), true), "the list is bounded");
		store.save_guild_preferences(Id(1), &value).unwrap();
		store
			.save_guild_preferences(Id(2), &GuildPreferences::default())
			.unwrap();
		assert_eq!(store.guild_preferences(Id(1)).unwrap(), value);
		assert_eq!(
			store.guild_preferences(Id(3)).unwrap(),
			GuildPreferences::default()
		);
		assert!(serde_json::to_vec(&value).unwrap().len() <= GuildPreferences::MAX_JSON_BYTES);
		value.hidden.push(Id(9999));
		assert_eq!(
			store.save_guild_preferences(Id(1), &value),
			Err(StoreError::Capacity)
		);
		value.hidden.pop();
		value.hidden[0] = value.hidden[1];
		assert_eq!(
			store.save_guild_preferences(Id(1), &value),
			Err(StoreError::Capacity)
		);
		store.forget_account(Id(1)).unwrap();
		assert_eq!(
			store.guild_preferences(Id(1)).unwrap(),
			GuildPreferences::default()
		);
		store
			.save_guild_preferences(
				Id(2),
				&GuildPreferences {
					hidden: vec![Id(9)],
				},
			)
			.unwrap();
		store
			.0
			.execute(
				"UPDATE guild_preferences SET value=?1 WHERE account='2'",
				[r#"{"hidden":["9","9"]}"#],
			)
			.unwrap();
		assert_eq!(
			store.guild_preferences(Id(2)),
			Err(StoreError::Incompatible)
		);
	}
}
