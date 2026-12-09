//! Host glue for the built-in VoiceRejoin plugin: device-preference conversion and the
//! wall-clock stamp. The decision state lives in [`ui::voice_rejoin`].
use std::time::{SystemTime, UNIX_EPOCH};

pub fn saved_from(stored: &local_store::VoiceRejoinChannel) -> ui::voice_rejoin::Saved {
	ui::voice_rejoin::Saved {
		account: stored.account,
		guild: stored.guild,
		channel: stored.channel,
		unix_seconds: stored.unix_seconds,
		muted: stored.muted,
		deafened: stored.deafened,
	}
}

pub fn stored_from(saved: ui::voice_rejoin::Saved) -> local_store::VoiceRejoinChannel {
	local_store::VoiceRejoinChannel {
		account: saved.account,
		guild: saved.guild,
		channel: saved.channel,
		unix_seconds: saved.unix_seconds,
		muted: saved.muted,
		deafened: saved.deafened,
	}
}

/// Seconds since the Unix epoch; a clock before the epoch counts as zero.
pub fn now() -> u64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map_or(0, |elapsed| elapsed.as_secs())
}
