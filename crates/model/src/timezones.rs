//! Fixed UTC offsets stored for people, independent of any timezone database.
//!
//! The client has no timezone database, so a stored offset never changes with daylight saving.

/// Earliest stored offset, UTC−12:00.
pub const MIN_OFFSET_MINUTES: i16 = -12 * 60;
/// Latest stored offset, UTC+14:00.
pub const MAX_OFFSET_MINUTES: i16 = 14 * 60;
/// Offsets advance in quarter hours, matching every civil offset in use.
pub const OFFSET_STEP_MINUTES: i16 = 15;

/// Whether `minutes` is a whole 15-minute offset inside UTC−12:00..=UTC+14:00.
pub fn valid_offset_minutes(minutes: i16) -> bool {
	(MIN_OFFSET_MINUTES..=MAX_OFFSET_MINUTES).contains(&minutes)
		&& minutes % OFFSET_STEP_MINUTES == 0
}

#[cfg(test)]
mod tests {
	#[test]
	fn offsets_accept_quarter_hours_inside_the_range_only() {
		for minutes in [
			super::MIN_OFFSET_MINUTES,
			super::MAX_OFFSET_MINUTES,
			0,
			330,
			-300,
			345,
		] {
			assert!(super::valid_offset_minutes(minutes), "{minutes}");
		}
		for minutes in [
			super::MIN_OFFSET_MINUTES - 15,
			super::MAX_OFFSET_MINUTES + 15,
			-1,
			7,
			59,
			841,
		] {
			assert!(!super::valid_offset_minutes(minutes), "{minutes}");
		}
	}
}
