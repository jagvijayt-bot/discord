//! MemberCount v2: the server rail's hover card gains voice, online and total counts.
//!
//! The client keeps one member list, for the conversation that is open, and the service's
//! member list update carries the server's `member_count`. The voice roster is the same one
//! the rail already reads for its participant previews. Anything not known is left out, so a
//! server whose member list was never opened keeps the plain name tooltip.

use client_core::State;
use model::Id;

/// What the hover card can say about one server this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RailSummary {
	/// People in the server's visible voice channels.
	pub(crate) voice: usize,
	/// People in the member list's non-offline groups, when a list for the server is loaded.
	pub(crate) online: Option<u64>,
	/// Everyone in the server, when the list or its `member_count` says.
	pub(crate) total: Option<u64>,
}

impl RailSummary {
	/// Localized hover-card lines in voice, online, total order; empty when nothing is known.
	pub(crate) fn lines(&self) -> Vec<String> {
		let mut lines = Vec::with_capacity(3);
		if self.voice > 0 {
			lines.push(crate::i18n::translate_count(
				"member-count-rail-voice",
				self.voice,
				&[],
			));
		}
		if let Some(online) = self.online {
			lines.push(crate::i18n::translate_count(
				"member-count-rail-online",
				count_usize(online),
				&[],
			));
		}
		if let Some(total) = self.total {
			lines.push(crate::i18n::translate_count(
				"member-count-rail-total",
				count_usize(total),
				&[],
			));
		}
		lines
	}

	/// Counting half, separate from the state so it is testable without a client.
	fn from_counts(groups: &[(String, u64)], member_count: u64, voice: usize) -> Self {
		if groups.is_empty() {
			return Self {
				voice,
				..Self::default()
			};
		}
		let (online, mut total) = crate::built_in_plugins::member_counts(groups);
		if total.is_none() && member_count >= online && member_count > 0 {
			// Large servers leave the offline group out of their list, but the list's
			// `member_count` still holds the server's size.
			total = Some(member_count);
		}
		Self {
			voice,
			online: Some(online),
			total,
		}
	}
}

/// Reads the loaded member list and the voice roster for `guild`.
pub(crate) fn rail_summary(state: &State, guild: Id) -> RailSummary {
	let voice = if state.gateway_connected {
		state
			.voice
			.roster
			.iter()
			.filter(|entry| entry.guild == guild && state.can_view(entry.channel))
			.count()
	} else {
		0
	};
	match state
		.members
		.as_ref()
		.filter(|list| list.guild == Some(guild))
	{
		Some(list) => RailSummary::from_counts(&list.groups, list.total, voice),
		None => RailSummary {
			voice,
			..RailSummary::default()
		},
	}
}

fn count_usize(count: u64) -> usize {
	usize::try_from(count).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn groups(list: &[(&str, u64)]) -> Vec<(String, u64)> {
		list.iter().map(|(id, n)| ((*id).to_owned(), *n)).collect()
	}

	#[test]
	fn counts_use_group_totals_and_fall_back_to_the_lists_member_count() {
		let summary = RailSummary::from_counts(&groups(&[("online", 10), ("offline", 40)]), 50, 3);
		assert_eq!(
			(summary.online, summary.total, summary.voice),
			(Some(10), Some(50), 3)
		);
		// A large server's list omits the offline group; `member_count` still gives the size.
		let large = RailSummary::from_counts(&groups(&[("online", 12)]), 5_000, 0);
		assert_eq!((large.online, large.total), (Some(12), Some(5_000)));
		// A stale `member_count` below the online groups is not a total.
		let stale = RailSummary::from_counts(&groups(&[("online", 12)]), 4, 0);
		assert_eq!(stale.total, None);
		// Without a loaded group list nothing is known about members.
		let unloaded = RailSummary::from_counts(&[], 5_000, 2);
		assert_eq!((unloaded.online, unloaded.total), (None, None));
	}
}
