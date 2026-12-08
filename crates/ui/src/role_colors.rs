//! Built-in RoleColorEverywhere plugin: each member's highest colored role, shared by the
//! name-bearing surfaces that opt in.
//!
//! The member list, mentions, typing and the voice roster already resolve colors through
//! `client_core`; these helpers give the remaining surfaces (group headings, voice tiles)
//! the same ordering without a second copy of the rule.
use model::{Id, permissions::Role, server_roles::Colors};

/// The highest-position role of `assigned` that carries a visible color, skipping
/// `@everyone` (whose ID is the guild's).
///
/// Ties keep the older (lower ID) role, matching the member list order in
/// `client_core`. An assigned list longer than the protocol bound resolves to no color
/// rather than guessing, and unreadable colors never win over a readable one below them.
pub(crate) fn highest_colored<'a>(
	roles: &'a [Role],
	assigned: &[Id],
	everyone: Id,
) -> Option<&'a Role> {
	if assigned.len() > model::permissions::MAX_MEMBER_ROLES {
		return None;
	}
	roles
		.iter()
		.filter(|role| role.id != everyone && assigned.contains(&role.id) && colored(role))
		.max_by(|left, right| left.cmp_hierarchy(right))
}

/// A color the client can paint: not the role-less zero, and inside `#RRGGBB` at every
/// gradient stop.
fn colored(role: &Role) -> bool {
	role.color != 0 && role.colors().valid()
}

/// The member's top colored role, from the roles the client already has for `guild`.
#[allow(dead_code)] // wired into the member list and voice roster in the same release.
pub(crate) fn member_colors(
	state: &client_core::State,
	guild: Id,
	member: &model::Member,
) -> Option<Colors> {
	assigned_colors(state, guild, &member.roles)
}

/// Colors of a member-list group heading: role groups take the role's own color, while the
/// online and offline groups stay neutral.
#[allow(dead_code)] // wired into the member list heading in the same release.
pub(crate) fn heading_colors(state: &client_core::State, guild: Id, group: &str) -> Option<Colors> {
	let id = group.parse::<u64>().ok().map(Id)?;
	state
		.guild_roles(guild)?
		.iter()
		.find(|role| role.id == id)
		.filter(|role| colored(role))
		.map(Role::colors)
}

/// The highest colored role of an explicit assignment, such as a message author's snapshot.
fn assigned_colors(state: &client_core::State, guild: Id, assigned: &[Id]) -> Option<Colors> {
	highest_colored(state.guild_roles(guild)?, assigned, guild).map(Role::colors)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn role(id: u64, position: i32, color: u32) -> Role {
		Role {
			id: Id(id),
			bits: 0,
			name: format!("role {id}"),
			color,
			secondary_color: None,
			tertiary_color: None,
			position,
			hoist: false,
			managed: false,
		}
	}

	const EVERYONE: Id = Id(10);

	#[test]
	fn the_highest_positioned_colored_role_wins() {
		let roles = [
			role(10, 99, 0xff0000), // @everyone: never a member's own color
			role(11, 1, 0x112233),
			role(12, 4, 0x445566),
			role(13, 6, 0), // hoisted but uncolored, so it is passed over
		];
		let assigned = [EVERYONE, Id(11), Id(12), Id(13)];
		assert_eq!(
			highest_colored(&roles, &assigned, EVERYONE).map(|role| role.id),
			Some(Id(12))
		);
	}

	#[test]
	fn equal_positions_keep_the_older_role_and_unreadable_colors_lose() {
		let mut broken = role(14, 8, 0x445566);
		broken.secondary_color = Some(0x1_000_000); // outside #RRGGBB
		let roles = [
			role(11, 2, 0x112233),
			role(12, 2, 0x445566),
			broken,
			role(15, 7, 0xffffff),
		];
		let tied = [Id(11), Id(12)];
		assert_eq!(
			highest_colored(&roles, &tied, EVERYONE).map(|role| role.id),
			Some(Id(11)),
			"the lower ID breaks a position tie"
		);
		assert_eq!(
			highest_colored(&roles, &[Id(14), Id(15)], EVERYONE).map(|role| role.id),
			Some(Id(15)),
			"a broken gradient falls through to the next readable role"
		);
		assert_eq!(
			highest_colored(&roles, &[Id(99)], EVERYONE),
			None,
			"roles the member does not have never color them"
		);
	}

	#[test]
	fn oversized_assignments_and_the_everyone_role_resolve_to_no_color() {
		let roles = [role(11, 1, 0x112233)];
		assert_eq!(highest_colored(&roles, &[EVERYONE], EVERYONE), None);
		let oversized = vec![Id(11); model::permissions::MAX_MEMBER_ROLES + 1];
		assert_eq!(highest_colored(&roles, &oversized, EVERYONE), None);
	}
}
