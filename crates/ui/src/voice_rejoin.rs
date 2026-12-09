//! The built-in VoiceRejoin plugin's decision state.
//!
//! A server voice channel is remembered when its connection is established and forgotten only
//! when the owner leaves on purpose. On the next launch the channel is rejoined once Discord is
//! ready, but only while the saved entry is recent, the channel is still visible and joinable,
//! and it is a server voice channel: direct and group calls would ring people.
use client_core::{State, auth::AuthState, voice::Phase};
use model::Id;

/// A saved channel older than this is not rejoined. Twelve hours covers a night away without
/// reopening a call the owner had long moved on from.
pub const MAX_AGE_SECONDS: u64 = 12 * 60 * 60;

/// The last server voice channel accepted for the next launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saved {
	pub account: Id,
	pub guild: Id,
	pub channel: Id,
	pub unix_seconds: u64,
	pub muted: bool,
	pub deafened: bool,
}

#[derive(Default)]
pub struct VoiceRejoin {
	saved: Option<Saved>,
	/// The one startup attempt has been made; later gateway reconnects must not join again.
	attempted: bool,
	/// A rejoin was requested; show its notice once the call connects.
	pending_toast: Option<(Id, Id)>,
}

impl VoiceRejoin {
	pub fn new(saved: Option<Saved>) -> Self {
		Self {
			saved,
			..Self::default()
		}
	}

	pub fn saved(&self) -> Option<Saved> {
		self.saved
	}

	/// Remembers a server call once its media is connected. DM and group calls never become a
	/// candidate, and returning `None` means there is nothing new to persist.
	pub fn connected(&mut self, state: &State, now: u64) -> Option<Saved> {
		let call = state.voice.active.as_ref()?;
		if !matches!(call.phase, Phase::Connected | Phase::Waiting) {
			return None;
		}
		// Only server voice channels: a DM or group call would ring people on the next launch.
		let guild = call.guild?;
		let account = state.user.as_ref()?.id;
		let muted = call.muted || call.deafened;
		// The timestamp only moves when the call or its mute/deafen state changes, so a
		// steady call is written once instead of on every frame.
		if self.saved.is_some_and(|saved| {
			saved.account == account
				&& saved.guild == guild
				&& saved.channel == call.channel
				&& saved.muted == muted
				&& saved.deafened == call.deafened
		}) {
			return None;
		}
		let next = Saved {
			account,
			guild,
			channel: call.channel,
			unix_seconds: now,
			muted,
			deafened: call.deafened,
		};
		self.saved = Some(next);
		Some(next)
	}

	/// The startup rejoin, once READY has delivered navigation and permissions. Returns the
	/// channel and the mute/deafen to join with. `None` also means the one attempt is spent when
	/// the channel is gone, expired or no longer joinable.
	pub fn take_startup(
		&mut self,
		state: &State,
		now: u64,
		start_muted: bool,
	) -> Option<(Id, bool, bool)> {
		if self.attempted || state.auth != AuthState::Authenticated || !state.gateway_connected {
			return None;
		}
		self.attempted = true;
		if state.voice.active.is_some() {
			return None;
		}
		let saved = self.saved?;
		if state
			.user
			.as_ref()
			.is_none_or(|user| user.id != saved.account)
			|| !fresh(saved.unix_seconds, now)
		{
			return None;
		}
		let channel = state.channel(saved.channel)?;
		if channel.guild != Some(saved.guild)
			|| channel.kind != 2
			|| !state.can_call(saved.channel)
			|| state.call_full(saved.channel).is_some()
		{
			return None;
		}
		self.pending_toast = Some((saved.guild, saved.channel));
		Some((saved.channel, start_muted || saved.muted, saved.deafened))
	}

	/// Spends the startup attempt without joining, for a launch that starts with the plugin
	/// switched off. Turning it on later must not join a call from a previous session.
	pub fn skip_startup(&mut self) {
		self.attempted = true;
	}

	/// The notice to show once the requested rejoin has connected. A call that failed or was
	/// replaced first drops the pending notice, so a later manual join is not mislabelled.
	pub fn take_connected_toast(&mut self, state: &State) -> Option<(Id, Id)> {
		let (guild, channel) = self.pending_toast?;
		let Some(call) = state
			.voice
			.active
			.as_ref()
			.filter(|call| call.channel == channel && call.guild == Some(guild))
		else {
			self.pending_toast = None;
			return None;
		};
		if call.phase == Phase::Failed {
			self.pending_toast = None;
			return None;
		}
		if matches!(call.phase, Phase::Connected | Phase::Waiting) {
			self.pending_toast = None;
			return Some((guild, channel));
		}
		None
	}

	/// A deliberate leave or a switch to another call: forget the saved channel so a later
	/// start never rejoins it. Returns whether a stored entry must be cleared on disk.
	pub fn left(&mut self) -> bool {
		self.pending_toast = None;
		self.attempted = true;
		self.saved.take().is_some()
	}
}

/// Whether an entry saved at `at` may be reopened at `now`. A timestamp in the future is
/// rejected too: the clock moved, so its age cannot be trusted.
pub fn fresh(at: u64, now: u64) -> bool {
	at <= now && now - at <= MAX_AGE_SECONDS
}

#[cfg(test)]
mod tests {
	use super::*;
	use model::{Channel, Guild, User};

	fn channel(id: u64, guild: Option<u64>, kind: u8) -> Channel {
		Channel {
			nsfw: false,
			topic: String::new(),
			user_limit: None,
			bitrate: None,
			slowmode: 0,
			id: Id(id),
			guild: guild.map(Id),
			kind,
			name: "Synthetic voice".into(),
			last_message: None,
			parent_id: None,
			position: 0,
			recipients: Vec::new(),
			icon: None,
			member_list_id: None,
			tags: None,
			message_count: None,
		}
	}

	fn state(channels: Vec<Channel>) -> State {
		let mut state = State {
			auth: AuthState::Authenticated,
			gateway_connected: true,
			user: Some(User {
				id: Id(1),
				name: "Owner".into(),
				avatar: None,
				webhook: false,
				kind: Default::default(),
				discriminator: 0,
				username: None,
				primary_guild: None,
				cosmetics: None,
			}),
			guilds: vec![Guild {
				banner: None,
				default_message_notifications: None,
				id: Id(10),
				name: "Synthetic".into(),
				icon: None,
				emojis: None,
				stickers: None,
			}],
			channels,
			..State::default()
		};
		// The account owns the guild, so every bit is allowed and the fixture needs no roles.
		state
			.permissions
			.replace(model::permissions::Snapshot {
				guilds: vec![model::permissions::Guild {
					id: Id(10),
					owner: Some(Id(1)),
					roles: Some(Vec::new()),
					member: None,
				}],
				channels: vec![model::permissions::Channel {
					id: Id(20),
					guild: Id(10),
					overwrites: Some(Vec::new()),
				}],
			})
			.unwrap();
		state
	}

	fn connect(state: &mut State, channel: Id) {
		state.start_call(channel, false).unwrap();
		let request = state.voice.active.as_ref().unwrap().request;
		state.apply_voice(client_core::voice::Event::Progress {
			channel,
			request,
			phase: Phase::Connected,
		});
	}

	fn saved() -> Saved {
		Saved {
			account: Id(1),
			guild: Id(10),
			channel: Id(20),
			unix_seconds: 1_000,
			muted: false,
			deafened: false,
		}
	}

	#[test]
	fn a_connected_server_call_is_remembered_and_a_deliberate_leave_forgets_it() {
		let mut state = state(vec![channel(20, Some(10), 2)]);
		connect(&mut state, Id(20));
		let mut rejoin = VoiceRejoin::new(None);
		let entry = rejoin.connected(&state, 2_000).expect("server call saved");
		assert_eq!(
			(entry.account, entry.guild, entry.channel),
			(Id(1), Id(10), Id(20))
		);
		assert_eq!(rejoin.saved(), Some(entry));
		// A steady call is written once; the timestamp must not refresh every frame.
		assert_eq!(rejoin.connected(&state, 3_000), None);
		assert_eq!(rejoin.saved(), Some(entry));
		assert!(rejoin.left(), "a stored call is cleared on leave");
		assert_eq!(rejoin.saved(), None);
		assert!(!rejoin.left(), "a second leave has nothing left to clear");
	}

	#[test]
	fn an_interrupted_session_keeps_the_saved_channel() {
		let mut state = state(vec![channel(20, Some(10), 2)]);
		connect(&mut state, Id(20));
		let mut rejoin = VoiceRejoin::new(None);
		rejoin.connected(&state, 2_000).expect("server call saved");
		// Closing the window or crashing drops the process without a Leave command, so the
		// next launch still sees the entry; a frame with no call must not forget it either.
		state.voice.active = None;
		assert_eq!(rejoin.connected(&state, 2_100), None);
		assert!(rejoin.saved().is_some_and(|s| s.unix_seconds == 2_000));
	}

	#[test]
	fn expired_or_future_entries_are_not_rejoined() {
		assert!(fresh(1_000, 1_000 + MAX_AGE_SECONDS));
		assert!(!fresh(1_000, 1_001 + MAX_AGE_SECONDS));
		assert!(!fresh(2_000, 1_999), "a clock change is not trusted");
		let state = state(vec![channel(20, Some(10), 2)]);
		let mut expired = VoiceRejoin::new(Some(Saved {
			unix_seconds: 1_000,
			..saved()
		}));
		assert_eq!(
			expired.take_startup(&state, 1_001 + MAX_AGE_SECONDS, true),
			None
		);
	}

	#[test]
	fn direct_calls_are_never_saved() {
		let mut state = state(vec![channel(40, None, 1)]);
		state.voice.active = Some(client_core::voice::Call {
			channel: Id(40),
			guild: None,
			connected_at: None,
			channel_started_at: None,
			server_muted: false,
			server_deafened: false,
			request: 7,
			phase: Phase::Connected,
			muted: false,
			deafened: false,
			participants: Vec::new(),
			camera: false,
			watching: [None; client_core::voice::MAX_WATCHED_STREAMS],
			error: None,
			reconnecting: None,
		});
		let mut rejoin = VoiceRejoin::new(None);
		assert_eq!(rejoin.connected(&state, 2_000), None);
		assert_eq!(rejoin.saved(), None);
	}

	#[test]
	fn a_missing_channel_or_a_lost_connect_permission_blocks_the_rejoin() {
		let now = 2_000;
		let missing = state(Vec::new());
		assert_eq!(
			VoiceRejoin::new(Some(saved())).take_startup(&missing, now, true),
			None
		);

		// The same channel without READY's permission snapshot is not joinable.
		let mut denied = state(vec![channel(20, Some(10), 2)]);
		denied.permissions = Default::default();
		assert!(!denied.can_call(Id(20)));
		assert_eq!(
			VoiceRejoin::new(Some(saved())).take_startup(&denied, now, true),
			None
		);

		let allowed = state(vec![channel(20, Some(10), 2)]);
		assert_eq!(
			VoiceRejoin::new(Some(saved())).take_startup(&allowed, now, true),
			Some((Id(20), true, false)),
			"the mute guard wins over a saved unmuted state"
		);
	}
}
