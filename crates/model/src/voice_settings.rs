//! Device-local microphone processing. Profiles leave the user's custom settings intact.
use serde::{Deserialize, Serialize};

/// Session-local frame-rate target for native camera capture and encoding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CameraFrameRate {
	Fps15,
	#[default]
	Fps30,
}

impl CameraFrameRate {
	/// Return the selected target in frames per second.
	pub const fn fps(self) -> u32 {
		match self {
			Self::Fps15 => 15,
			Self::Fps30 => 30,
		}
	}
}

/// Bitrate a voice channel uses when the service did not send one, as in DM and group calls.
pub const DEFAULT_CHANNEL_BITRATE: u32 = 64_000;

/// How the microphone is encoded in calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicrophoneQuality {
	/// Like Discord's own client: the channel's bitrate, variable, with in-band loss recovery.
	#[default]
	Channel,
	/// Stereo Opus at the 510 kb/s maximum, constant bitrate, without loss recovery.
	Maximum,
}
impl MicrophoneQuality {
	/// Opus target in bits per second for a channel bitrate, if known.
	pub fn bitrate(self, channel: Option<u32>) -> u32 {
		match self {
			Self::Channel => channel
				.unwrap_or(DEFAULT_CHANNEL_BITRATE)
				.clamp(8_000, 510_000),
			Self::Maximum => 510_000,
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputProfile {
	#[default]
	VoiceIsolation,
	Studio,
	Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoiseSuppression {
	Off,
	RnNoise,
	WebRtc,
	DeepFilterNet,
	/// DeepFilterNet while this device keeps up with it, RNNoise once it does not.
	#[default]
	Auto,
}
impl NoiseSuppression {
	/// How much longer than RNNoise's 10 ms this choice can hold audio back. Push-to-talk
	/// keeps transmitting this long past its release delay, so the end of a word gets out.
	pub const fn extra_delay(self) -> std::time::Duration {
		std::time::Duration::from_millis(match self {
			Self::DeepFilterNet | Self::Auto => 20,
			Self::Off | Self::RnNoise | Self::WebRtc => 0,
		})
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Processing {
	pub suppression: NoiseSuppression,
	/// WebRTC and DeepFilterNet suppression strength, from low (0) through very high (3).
	pub suppression_level: u8,
	pub echo_cancellation: bool,
	pub automatic_gain: bool,
	/// None is an open microphone; otherwise a dBFS threshold with a short release hold.
	pub sensitivity_db: Option<i16>,
}
impl Default for Processing {
	fn default() -> Self {
		Self {
			suppression: NoiseSuppression::Auto,
			suppression_level: 2,
			echo_cancellation: true,
			automatic_gain: true,
			sensitivity_db: Some(-55),
		}
	}
}
impl Processing {
	pub fn is_valid(self) -> bool {
		self.suppression_level <= 3 && self.sensitivity_db.is_none_or(|db| (-80..=0).contains(&db))
	}
	pub fn studio() -> Self {
		Self {
			suppression: NoiseSuppression::Off,
			suppression_level: 0,
			echo_cancellation: false,
			automatic_gain: false,
			sensitivity_db: None,
		}
	}
}

/// Microphone effect applied after noise suppression and gain, before Opus encoding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoiceChangerPreset {
	#[default]
	Off,
	/// Pitch down four semitones.
	Deeper,
	/// Pitch up four semitones.
	Higher,
	/// Pitch up eight semitones.
	Chipmunk,
	/// Pitch down eight semitones with a low-pass.
	Demon,
	/// Ring modulation with a fixed carrier.
	Robot,
	/// Telephone band-pass with light saturation.
	Radio,
	/// The pitch slider below.
	Custom,
}
impl VoiceChangerPreset {
	pub const fn as_u8(self) -> u8 {
		match self {
			Self::Off => 0,
			Self::Deeper => 1,
			Self::Higher => 2,
			Self::Chipmunk => 3,
			Self::Demon => 4,
			Self::Robot => 5,
			Self::Radio => 6,
			Self::Custom => 7,
		}
	}
	pub const fn from_u8(value: u8) -> Self {
		match value {
			1 => Self::Deeper,
			2 => Self::Higher,
			3 => Self::Chipmunk,
			4 => Self::Demon,
			5 => Self::Robot,
			6 => Self::Radio,
			7 => Self::Custom,
			_ => Self::Off,
		}
	}
}

/// Device-local voice changer choice. Absent in preferences saved before 1.4.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceChanger {
	pub preset: VoiceChangerPreset,
	/// Custom pitch in semitones, from -12 to +12.
	pub pitch_semitones: i8,
}
impl VoiceChanger {
	pub const MIN_SEMITONES: i8 = -12;
	pub const MAX_SEMITONES: i8 = 12;

	pub fn sanitized(self) -> Self {
		Self {
			preset: self.preset,
			pitch_semitones: self
				.pitch_semitones
				.clamp(Self::MIN_SEMITONES, Self::MAX_SEMITONES),
		}
	}
	pub fn is_valid(self) -> bool {
		(Self::MIN_SEMITONES..=Self::MAX_SEMITONES).contains(&self.pitch_semitones)
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceProcessing {
	pub profile: InputProfile,
	pub custom: Processing,
}
impl VoiceProcessing {
	pub fn effective(self) -> Processing {
		match self.profile {
			InputProfile::VoiceIsolation => Processing::default(),
			InputProfile::Studio => Processing::studio(),
			InputProfile::Custom => self.custom,
		}
	}
	pub fn from_legacy(noise_suppression: bool) -> Self {
		Self {
			profile: InputProfile::Custom,
			custom: Processing {
				suppression: if noise_suppression {
					NoiseSuppression::RnNoise
				} else {
					NoiseSuppression::Off
				},
				echo_cancellation: true,
				..Processing::studio()
			},
		}
	}
	/// Editing a preset starts from its visible values, rather than hidden custom values.
	pub fn edit(&mut self) -> &mut Processing {
		if self.profile != InputProfile::Custom {
			self.custom = self.effective();
		}
		self.profile = InputProfile::Custom;
		&mut self.custom
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn microphone_follows_the_channel_unless_maximum() {
		assert_eq!(MicrophoneQuality::default(), MicrophoneQuality::Channel);
		assert_eq!(MicrophoneQuality::Channel.bitrate(None), 64_000);
		assert_eq!(MicrophoneQuality::Channel.bitrate(Some(96_000)), 96_000);
		assert_eq!(MicrophoneQuality::Channel.bitrate(Some(1)), 8_000);
		assert_eq!(MicrophoneQuality::Channel.bitrate(Some(u32::MAX)), 510_000);
		assert_eq!(MicrophoneQuality::Maximum.bitrate(Some(64_000)), 510_000);
	}
}
