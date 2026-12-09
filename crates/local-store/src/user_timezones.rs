use super::{LocalStore, Result, StoreError};
use model::Id;
use rusqlite::params;
use std::collections::BTreeSet;

/// Most people one account may keep a timezone for; the oldest entry is dropped beyond this.
pub const MAX_USER_TIMEZONES: usize = 1000;

impl LocalStore {
	/// The account's saved offsets, oldest set first. Rows that fail validation are skipped.
	pub fn user_timezones(&self, account: Id) -> Result<Vec<(Id, i16)>> {
		let mut query = self.0.prepare(
			"SELECT user, offset_minutes FROM user_timezones WHERE account=?1 ORDER BY position LIMIT 1000",
		)?;
		let rows = query.query_map([account.to_string()], |row| {
			Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
		})?;
		let mut values = Vec::new();
		let mut seen = BTreeSet::new();
		for row in rows {
			let (user, offset) = row?;
			let Ok(user) = user.parse::<Id>() else {
				continue;
			};
			let Ok(offset) = i16::try_from(offset) else {
				continue;
			};
			if user.0 == 0 || !model::timezones::valid_offset_minutes(offset) || !seen.insert(user)
			{
				continue;
			}
			values.push((user, offset));
		}
		Ok(values)
	}

	/// Replaces the account's offsets atomically, keeping the newest [`MAX_USER_TIMEZONES`].
	pub fn save_user_timezones(&mut self, account: Id, values: &[(Id, i16)]) -> Result<()> {
		if account.0 == 0 {
			return Err(StoreError::Capacity);
		}
		let mut seen = BTreeSet::new();
		for (user, offset) in values {
			if user.0 == 0
				|| !model::timezones::valid_offset_minutes(*offset)
				|| !seen.insert(*user)
			{
				return Err(StoreError::Capacity);
			}
		}
		let values = &values[values.len().saturating_sub(MAX_USER_TIMEZONES)..];
		let transaction = self.0.transaction()?;
		transaction.execute(
			"DELETE FROM user_timezones WHERE account=?1",
			[account.to_string()],
		)?;
		{
			let mut statement = transaction.prepare(
				"INSERT INTO user_timezones(account,user,position,offset_minutes) VALUES(?1,?2,?3,?4)",
			)?;
			for (position, (user, offset)) in values.iter().enumerate() {
				statement.execute(params![
					account.to_string(),
					user.to_string(),
					position as i64,
					i32::from(*offset)
				])?;
			}
		}
		transaction.commit()?;
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn user_timezones_are_bounded_per_account_and_skip_invalid_rows() {
		let mut store =
			LocalStore::initialize(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
		let newest = Id(MAX_USER_TIMEZONES as u64 + 1);
		let values: Vec<(Id, i16)> = (1..=newest.0).map(|id| (Id(id), 60)).collect();
		store.save_user_timezones(Id(1), &values).unwrap();
		store.save_user_timezones(Id(2), &[(Id(7), -300)]).unwrap();
		let saved = store.user_timezones(Id(1)).unwrap();
		assert_eq!(saved.len(), MAX_USER_TIMEZONES);
		// The oldest-set entry is the one beyond the bound.
		assert_eq!(saved.first(), Some(&(Id(2), 60)));
		assert_eq!(saved.last(), Some(&(newest, 60)));
		assert_eq!(store.user_timezones(Id(2)).unwrap(), vec![(Id(7), -300)]);
		assert!(store.user_timezones(Id(3)).unwrap().is_empty());
		assert_eq!(
			store.save_user_timezones(Id(1), &[(Id(1), 7)]),
			Err(StoreError::Capacity)
		);
		assert_eq!(
			store.save_user_timezones(Id(1), &[(Id(1), 900)]),
			Err(StoreError::Capacity)
		);
		assert_eq!(
			store.save_user_timezones(Id(1), &[(Id(1), 60), (Id(1), 120)]),
			Err(StoreError::Capacity)
		);
		// Bound reads too, even when an externally modified database bypassed its constraints.
		store
			.0
			.execute_batch("PRAGMA ignore_check_constraints=ON;")
			.unwrap();
		store
			.0
			.execute(
				"INSERT INTO user_timezones(account,user,position,offset_minutes) VALUES('2','8',1,7),('2','9',2,900),('2','10',3,345)",
				[],
			)
			.unwrap();
		assert_eq!(
			store.user_timezones(Id(2)).unwrap(),
			vec![(Id(7), -300), (Id(10), 345)]
		);
	}
}
