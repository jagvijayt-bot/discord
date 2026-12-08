//! macOS authorization before CoreAudio input. No audio is captured here.
#![allow(unsafe_code)]

use super::Gate;
use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use std::{
	sync::{atomic::Ordering, mpsc},
	time::{Duration, Instant},
};

const DENIED: &str = "Microphone access denied. Allow Melon Discord (or your terminal for cargo run) in System Settings > Privacy & Security > Microphone, then rejoin.";
const RECORDING_DENIED: &str = "Microphone access denied. Allow Melon Discord (or your terminal for cargo run) in System Settings > Privacy & Security > Microphone, then start recording again.";
const UNAVAILABLE: &str = "macOS microphone authorization is unavailable";

/// The system's answer so far: a decided status, or a prompt whose reply arrives on a channel.
enum Access {
	Authorized,
	Pending(mpsc::Receiver<bool>),
	Denied,
	Unavailable,
}

fn request_access() -> Access {
	// SAFETY: AVMediaTypeAudio is the framework's valid process-lifetime media constant.
	// These class methods are callable off the main thread. AVFoundation copies the
	// completion block; it owns only a bounded sender and never accesses UI or devices.
	unsafe {
		let Some(media) = AVMediaTypeAudio else {
			return Access::Unavailable;
		};
		match AVCaptureDevice::authorizationStatusForMediaType(media) {
			AVAuthorizationStatus::Authorized => Access::Authorized,
			AVAuthorizationStatus::NotDetermined => {
				let (send, receive) = mpsc::sync_channel(1);
				let completion = RcBlock::new(move |granted: Bool| {
					let _ = send.try_send(granted.as_bool());
				});
				AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &completion);
				Access::Pending(receive)
			}
			_ => Access::Denied,
		}
	}
}

pub(super) fn authorize(gate: &Gate, revision: u64) -> Result<(), &'static str> {
	match request_access() {
		Access::Authorized => Ok(()),
		Access::Pending(result) => wait_for_authorization(gate, revision, result),
		Access::Denied => Err(DENIED),
		Access::Unavailable => Err(UNAVAILABLE),
	}
}

/// Recording has no call and no gate to cancel against, so only the system prompt decides.
pub(super) fn authorize_recording() -> Result<(), String> {
	let result = match request_access() {
		Access::Authorized => return Ok(()),
		Access::Pending(result) => result,
		Access::Denied => return Err(RECORDING_DENIED.to_owned()),
		Access::Unavailable => return Err(UNAVAILABLE.to_owned()),
	};
	let deadline = Instant::now() + Duration::from_secs(20);
	loop {
		match result.recv_timeout(Duration::from_millis(100)) {
			Ok(true) => return Ok(()),
			Ok(false) => return Err(RECORDING_DENIED.to_owned()),
			Err(mpsc::RecvTimeoutError::Disconnected) => {
				return Err("macOS microphone permission request did not complete".to_owned());
			}
			Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
				return Err(
					"Microphone permission timed out. Respond to the macOS prompt, then start recording again."
						.to_owned(),
				);
			}
			Err(mpsc::RecvTimeoutError::Timeout) => {}
		}
	}
}

fn wait_for_authorization(
	gate: &Gate,
	revision: u64,
	result: mpsc::Receiver<bool>,
) -> Result<(), &'static str> {
	let deadline = Instant::now() + Duration::from_secs(20);
	loop {
		if gate.stopped.load(Ordering::Acquire)
			|| !gate.ready.load(Ordering::Acquire)
			|| gate.revision.load(Ordering::Acquire) != revision
		{
			return Err("Call changed while waiting for microphone permission");
		}
		match result.recv_timeout(Duration::from_millis(100)) {
			Ok(true) => return Ok(()),
			Ok(false) => return Err(DENIED),
			Err(mpsc::RecvTimeoutError::Disconnected) => {
				return Err("macOS microphone permission request did not complete");
			}
			Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
				return Err(
					"Microphone permission timed out. Respond to the macOS prompt, then rejoin.",
				);
			}
			Err(mpsc::RecvTimeoutError::Timeout) => {}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn permission_result_and_cancellation_never_open_devices() {
		let gate = Gate::default();
		gate.ready.store(true, Ordering::Release);
		let revision = gate.revision.load(Ordering::Acquire);
		for allowed in [true, false] {
			let (send, receive) = mpsc::sync_channel(1);
			send.try_send(allowed).unwrap();
			assert_eq!(
				wait_for_authorization(&gate, revision, receive).is_ok(),
				allowed
			);
		}
		let (send, receive) = mpsc::sync_channel(1);
		send.try_send(true).unwrap();
		gate.stopped.store(true, Ordering::Release);
		assert!(wait_for_authorization(&gate, revision, receive).is_err());
	}
}
