//! One process-wide RAM allowance for the interface's bounded pixel caches.
//!
//! Image textures, decoded animation frames, emoji artwork, fitted thumbnails and the decoded
//! source copies all ask this type for their byte and item ceiling. The performance overlay
//! reads the same numbers, so what it reports is what eviction enforces. Low-memory mode halves
//! every allowance and shortens the idle deadline after which off-screen animation frames are
//! released.
use std::time::Duration;

const MIB: usize = 1024 * 1024;

/// Textures plus decoded sources, including inline media and the image viewer.
pub(crate) const TEXTURE_BYTES: usize = 128 * MIB;
/// Decoded animation frames plus their playback textures.
pub(crate) const ANIMATION_BYTES: usize = 64 * MIB;

const ARTWORK_TEXTURES: usize = 48 * MIB;
const EMOJI_TEXTURES: usize = 8 * MIB;
const FITTED_TEXTURES: usize = 8 * MIB;
const SOURCE_IMAGES: usize = 16 * MIB;
const INLINE_STILLS: usize = 24 * MIB;
const VIEWER_STILLS: usize = 24 * MIB;
const ARTWORK_ANIMATIONS: usize = 16 * MIB;
const INLINE_ANIMATIONS: usize = 24 * MIB;
const VIEWER_ANIMATIONS: usize = 24 * MIB;

const ARTWORK_TEXTURE_ITEMS: usize = 512;
const EMOJI_TEXTURE_ITEMS: usize = 1024;
const INLINE_STILL_ITEMS: usize = 384;
const VIEWER_STILL_ITEMS: usize = 16;
const ARTWORK_ANIMATION_ITEMS: usize = 128;
const INLINE_ANIMATION_ITEMS: usize = 96;
const VIEWER_ANIMATION_ITEMS: usize = 16;

/// Decoded frames of an animation that stopped painting are released after this long.
pub(crate) const IDLE_FRAMES: Duration = Duration::from_secs(5);
/// Low-memory mode keeps an off-screen animation only this long, so scroll-back redraws stills.
const LOW_MEMORY_IDLE_FRAMES: Duration = Duration::from_millis(750);

/// The shared allowance the UI pixel caches and the performance overlay both read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MemoryBudget {
	low_memory: bool,
}

impl MemoryBudget {
	/// Returns whether the mode changed, so the caller knows to trim immediately.
	pub(crate) fn set_low_memory(&mut self, enabled: bool) -> bool {
		if self.low_memory == enabled {
			return false;
		}
		self.low_memory = enabled;
		true
	}
	fn scale(self, bytes: usize) -> usize {
		if self.low_memory { bytes / 2 } else { bytes }
	}
	fn items(self, items: usize) -> usize {
		if self.low_memory {
			(items / 2).max(1)
		} else {
			items
		}
	}
	/// Total textures and decoded sources allowed across every image cache.
	pub(crate) fn texture_bytes(self) -> usize {
		self.scale(TEXTURE_BYTES)
	}
	/// Total decoded animation frames and playback textures allowed.
	pub(crate) fn animation_bytes(self) -> usize {
		self.scale(ANIMATION_BYTES)
	}
	pub(crate) fn artwork_texture_bytes(self) -> usize {
		self.scale(ARTWORK_TEXTURES)
	}
	pub(crate) fn artwork_texture_items(self) -> usize {
		self.items(ARTWORK_TEXTURE_ITEMS)
	}
	pub(crate) fn emoji_texture_bytes(self) -> usize {
		self.scale(EMOJI_TEXTURES)
	}
	pub(crate) fn emoji_texture_items(self) -> usize {
		self.items(EMOJI_TEXTURE_ITEMS)
	}
	pub(crate) fn fitted_texture_bytes(self) -> usize {
		self.scale(FITTED_TEXTURES)
	}
	pub(crate) fn source_image_bytes(self) -> usize {
		self.scale(SOURCE_IMAGES)
	}
	pub(crate) fn inline_still_bytes(self) -> usize {
		self.scale(INLINE_STILLS)
	}
	pub(crate) fn inline_still_items(self) -> usize {
		self.items(INLINE_STILL_ITEMS)
	}
	pub(crate) fn viewer_still_bytes(self) -> usize {
		self.scale(VIEWER_STILLS)
	}
	pub(crate) fn viewer_still_items(self) -> usize {
		self.items(VIEWER_STILL_ITEMS)
	}
	pub(crate) fn artwork_animation_bytes(self) -> usize {
		self.scale(ARTWORK_ANIMATIONS)
	}
	pub(crate) fn artwork_animation_items(self) -> usize {
		self.items(ARTWORK_ANIMATION_ITEMS)
	}
	pub(crate) fn inline_animation_bytes(self) -> usize {
		self.scale(INLINE_ANIMATIONS)
	}
	pub(crate) fn inline_animation_items(self) -> usize {
		self.items(INLINE_ANIMATION_ITEMS)
	}
	pub(crate) fn viewer_animation_bytes(self) -> usize {
		self.scale(VIEWER_ANIMATIONS)
	}
	pub(crate) fn viewer_animation_items(self) -> usize {
		self.items(VIEWER_ANIMATION_ITEMS)
	}
	/// Largest decoded clip accepted for one inline or viewer animation.
	pub(crate) fn inline_frame_bytes(self) -> usize {
		self.inline_animation_bytes()
	}
	pub(crate) fn viewer_frame_bytes(self) -> usize {
		self.viewer_animation_bytes()
	}
	/// How long decoded frames of an off-screen animation stay in RAM.
	pub(crate) fn idle_frames(self) -> Duration {
		if self.low_memory {
			LOW_MEMORY_IDLE_FRAMES
		} else {
			IDLE_FRAMES
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sub_allowances_add_up_and_low_memory_halves_them() {
		let normal = MemoryBudget::default();
		assert_eq!(
			normal.artwork_texture_bytes()
				+ normal.emoji_texture_bytes()
				+ normal.fitted_texture_bytes()
				+ normal.source_image_bytes()
				+ normal.inline_still_bytes()
				+ normal.viewer_still_bytes(),
			normal.texture_bytes()
		);
		assert_eq!(
			normal.artwork_animation_bytes()
				+ normal.inline_animation_bytes()
				+ normal.viewer_animation_bytes(),
			normal.animation_bytes()
		);
		assert_eq!(normal.texture_bytes(), 128 * MIB);
		assert_eq!(normal.animation_bytes(), 64 * MIB);
		assert_eq!(normal.idle_frames(), IDLE_FRAMES);

		let mut low = normal;
		assert!(low.set_low_memory(true));
		assert!(!low.set_low_memory(true));
		assert_eq!(low.texture_bytes(), 64 * MIB);
		assert_eq!(low.animation_bytes(), 32 * MIB);
		assert_eq!(low.artwork_texture_bytes(), 24 * MIB);
		assert_eq!(low.artwork_texture_items(), 256);
		assert_eq!(low.inline_frame_bytes(), 12 * MIB);
		assert_eq!(low.idle_frames(), LOW_MEMORY_IDLE_FRAMES);
		assert!(low.idle_frames() < normal.idle_frames());
	}
}
