//! Native background blur; transparency itself remains owned by winit/eframe.
use std::sync::Arc;
use winit::window::Window;

#[cfg(target_os = "windows")]
mod dwm;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod x11;

/// Whether Windows visual styles are on. With them off (the classic look) native windows are
/// square, so Serein's window should not ask DWM for rounded corners either.
#[cfg(target_os = "windows")]
pub fn visual_styles() -> bool {
	dwm::visual_styles()
}

/// Whether this platform can draw a native blurred system backdrop behind a translucent window.
/// Returns `false` on Windows 10 (pre-22621) or when DWM composition is disabled so Liquid Glass
/// degrades to its opaque aurora fallback instead of showing a black window.
pub fn supports_system_backdrop() -> bool {
	#[cfg(target_os = "windows")]
	{
		dwm::supports_system_backdrop()
	}
	#[cfg(not(target_os = "windows"))]
	{
		true
	}
}

pub struct Blur {
	#[cfg(target_os = "linux")]
	wayland: Option<wayland::Blur>,
	#[cfg(target_os = "macos")]
	macos: Option<macos::Blur>,
	requested_enabled: bool,
	native_active: bool,
	#[cfg(target_os = "windows")]
	decorated: bool,
	#[cfg(any(target_os = "windows", target_os = "macos"))]
	dark_mode: Option<bool>,
	// Keep the native display and surface alive until the protocol objects are dropped.
	window: Arc<Window>,
}

impl Blur {
	/// Initialize once on the window thread, before rendering starts.
	pub fn new(window: Arc<Window>) -> Self {
		Self {
			#[cfg(target_os = "linux")]
			wayland: wayland::Blur::new(&window),
			#[cfg(target_os = "macos")]
			macos: macos::Blur::new(&window),
			requested_enabled: false,
			native_active: false,
			#[cfg(target_os = "windows")]
			decorated: window.is_decorated(),
			#[cfg(any(target_os = "windows", target_os = "macos"))]
			dark_mode: None,
			window,
		}
	}

	/// Whether a native blurred system backdrop is currently active on this window.
	pub fn is_active(&self) -> bool {
		self.native_active
	}

	/// Keep the native backdrop and glass tint dark/light in step with the app theme.
	pub fn set_dark_mode(&mut self, dark: bool) {
		#[cfg(any(target_os = "windows", target_os = "macos"))]
		{
			if self.dark_mode == Some(dark) {
				return;
			}
			self.dark_mode = Some(dark);
		}
		#[cfg(target_os = "windows")]
		{
			if let Err(error) = dwm::set_dark_mode(&self.window, dark) {
				eprintln!("Window dark mode: {error}");
			}
		}
		#[cfg(target_os = "macos")]
		{
			if let Some(macos) = &self.macos {
				macos.set_dark_mode(dark);
			}
		}
		#[cfg(not(any(target_os = "windows", target_os = "macos")))]
		let _ = dark;
	}

	/// Linux Wayland: keep the blur inside a rounded window of `[width, height, radius]`
	/// surface-local pixels, or `None` for the whole surface. Applied by the next `set_enabled`.
	pub fn set_rounded_shape(&mut self, shape: Option<[i32; 3]>) {
		#[cfg(target_os = "linux")]
		if let Some(wayland) = &mut self.wayland {
			wayland.set_shape(shape);
		}
		#[cfg(not(target_os = "linux"))]
		let _ = shape;
	}

	pub fn set_enabled(&mut self, enabled: bool) {
		#[cfg(target_os = "linux")]
		let (requested, fallback_enabled) = if let Some(wayland) = &mut self.wayland {
			// Prefer the standard protocol; retain winit's KDE fallback without stacking effects.
			let supported = wayland.set_enabled(enabled);
			(enabled, enabled && !supported)
		} else {
			(enabled, enabled)
		};
		#[cfg(not(target_os = "linux"))]
		let requested = enabled;
		let unchanged = requested == self.requested_enabled;
		#[cfg(target_os = "windows")]
		let unchanged = unchanged && self.decorated == self.window.is_decorated();
		if unchanged {
			return;
		}
		self.requested_enabled = requested;
		#[cfg(target_os = "windows")]
		{
			self.decorated = self.window.is_decorated();
			match dwm::set_system_backdrop(&self.window, requested) {
				Ok(()) => self.native_active = requested,
				Err(error) => {
					self.native_active = false;
					if requested {
						eprintln!("Window blur: {error}");
					}
				}
			}
		}
		#[cfg(target_os = "linux")]
		{
			use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
			if matches!(
				self.window.window_handle().map(|h| h.as_raw()),
				Ok(RawWindowHandle::Xlib(_))
			) {
				match x11::set_blur(&self.window, fallback_enabled) {
					Ok(()) => self.native_active = requested,
					Err(error) => {
						self.native_active = false;
						eprintln!("Window blur: {error}");
					}
				}
			} else {
				self.window.set_blur(fallback_enabled);
				self.native_active = requested;
			}
		}
		#[cfg(target_os = "macos")]
		{
			if let Some(macos) = &self.macos {
				macos.set_enabled(requested);
			} else {
				self.window.set_blur(requested);
			}
			self.native_active = requested;
		}
		#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
		{
			self.window.set_blur(requested);
			self.native_active = requested;
		}
	}
}
