use crate::Id;

/// Device-local server rail preferences, isolated by account; never synchronized to Discord.
/// Hidden servers stay reachable from links, search and the quick switcher.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GuildPreferences {
	/// Servers hidden from the rail, oldest hide first.
	pub hidden: Vec<Id>,
}

impl GuildPreferences {
	/// Most hidden servers kept, so one account preference stays small.
	pub const MAX_HIDDEN: usize = 500;
	pub const MAX_JSON_BYTES: usize = 16384;

	pub fn is_valid(&self) -> bool {
		self.hidden.len() <= Self::MAX_HIDDEN
			// `retain_known` and pushes can leave growth slack; keep the allocation bounded.
			&& self.hidden.capacity() <= Self::MAX_HIDDEN * 2
			&& self
				.hidden
				.iter()
				.enumerate()
				.all(|(index, id)| id.0 != 0 && !self.hidden[..index].contains(id))
	}

	pub fn is_hidden(&self, guild: Id) -> bool {
		self.hidden.contains(&guild)
	}

	/// Idempotent. Returns whether the list changed.
	pub fn set_hidden(&mut self, guild: Id, hidden: bool) -> bool {
		if guild.0 == 0 || !self.is_valid() || self.is_hidden(guild) == hidden {
			return false;
		}
		if hidden {
			if self.hidden.len() >= Self::MAX_HIDDEN {
				return false;
			}
			self.hidden.push(guild);
		} else {
			self.hidden.retain(|id| *id != guild);
		}
		true
	}

	/// Drops hidden servers the current guild list does not contain. Returns whether it changed.
	pub fn retain_known(&mut self, known: impl Fn(Id) -> bool) -> bool {
		let before = self.hidden.len();
		self.hidden.retain(|id| known(*id));
		before != self.hidden.len()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn hiding_is_idempotent_and_pruning_keeps_servers_that_still_exist() {
		let mut preferences = GuildPreferences::default();
		assert!(preferences.set_hidden(Id(1), true));
		assert!(!preferences.set_hidden(Id(1), true));
		assert!(preferences.set_hidden(Id(2), true));
		assert!(preferences.set_hidden(Id(3), true));
		assert!(preferences.set_hidden(Id(2), false));
		assert_eq!(preferences.hidden, [Id(1), Id(3)]);
		assert!(preferences.retain_known(|id| id != Id(3)));
		assert_eq!(preferences.hidden, [Id(1)]);
		assert!(!preferences.retain_known(|_| true));
	}
}
