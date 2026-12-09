use local_store::AppPreferences;

pub const MIN_WINDOW_SIZE: [u32; 2] = [600, 520];
pub const DEFAULT_WINDOW_SIZE: [u32; 2] = [1120, 760];

/// Whether a logical size is one the user can actually resize the window to. A smaller size is
/// a collapsed or interrupted window, not a placement to restore or save.
pub fn window_size_is_usable(size: [u32; 2]) -> bool {
	size[0] >= MIN_WINDOW_SIZE[0] && size[1] >= MIN_WINDOW_SIZE[1]
}

/// A saved placement must never replay a collapse: a webview that shrank the window, or a
/// window manager that reported a thumbnail-sized inner rectangle, leaves a size below the
/// app's minimum. Replace only that size, keeping the position and maximized state.
pub fn saved_window_geometry(geometry: local_store::WindowGeometry) -> local_store::WindowGeometry {
	if window_size_is_usable(geometry.size) {
		geometry
	} else {
		local_store::WindowGeometry {
			size: DEFAULT_WINDOW_SIZE,
			..geometry
		}
	}
}

/// The smallest inner size the window can currently have, in physical pixels. The monitor can
/// be smaller than the usual minimum, so this uses the same clamp as the minimum update.
pub fn minimum_inner_size(window: &winit::window::Window) -> winit::dpi::PhysicalSize<u32> {
	let scale = window.scale_factor();
	let inner = window.inner_size();
	let outer = window.outer_size();
	let frame = [
		outer.width.saturating_sub(inner.width),
		outer.height.saturating_sub(inner.height),
	];
	let fallback = winit::dpi::LogicalSize::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1])
		.to_physical::<u32>(scale);
	let Some(monitor) = window.current_monitor() else {
		return fallback;
	};
	let available = monitor.size();
	if available.width == 0 || available.height == 0 {
		return fallback;
	}
	window_minimum(available, frame, scale)
}

/// Requests the saved inner size only while the platform has the window below the smallest
/// size a user could resize it to. At or above that size the window belongs to the user, so a
/// deliberate resize is never undone. Returns whether a restore was requested.
pub fn restore_collapsed_window(
	window: &winit::window::Window,
	target: winit::dpi::LogicalSize<u32>,
) -> bool {
	let minimum = minimum_inner_size(window);
	let size = window.inner_size();
	if size.width >= minimum.width && size.height >= minimum.height {
		return false;
	}
	let _ = window.request_inner_size(target);
	true
}

#[derive(Default)]
pub struct Settings {
	pub current: AppPreferences,
	pub loaded: bool,
	pub state: crate::toggle_setting::Settings,
}

impl Settings {
	pub fn from_preferences(value: Result<AppPreferences, local_store::StoreError>) -> Self {
		let mut settings = Self {
			loaded: value.is_ok(),
			current: value.unwrap_or_default(),
			..Self::default()
		};
		settings.state.failed = !settings.loaded;
		settings
	}
	pub fn save(&mut self, cache: Option<&crate::cache::Cache>, generation: u64) -> bool {
		// Never replace an unread preference row with startup defaults after a read failure.
		if !self.loaded {
			self.state.failed = true;
			return false;
		}
		if !self.state.dirty || self.state.saving {
			return false;
		}
		let accepted = cache.is_some_and(|cache| {
			cache.queue(
				generation,
				model::Id(0),
				crate::cache::Operation::SaveAppPreferences(Box::new(self.current.clone())),
			)
		});
		// A full cache queue must not turn a device preference into a session-only change.
		self.state.dirty = !accepted;
		self.state.saving = accepted;
		self.state.failed = !accepted;
		accepted
	}
	/// Replaces the VoiceRejoin channel remembered for the next launch, or clears it after a
	/// deliberate leave. The host owns this write because it happens outside the settings UI.
	pub fn set_voice_rejoin(&mut self, value: Option<local_store::VoiceRejoinChannel>) {
		if self.current.voice_rejoin.last_channel == value {
			return;
		}
		self.current.voice_rejoin.last_channel = value;
		if self.loaded {
			self.state.dirty = true;
		} else {
			self.state.failed = true;
		}
	}
	/// Marks changed, valid device preferences for asynchronous persistence.
	pub fn observe(&mut self, ui: &ui::MessagingUi) {
		let background = ui::background::style();
		let mut value = AppPreferences {
			window_geometry: self.current.window_geometry,
			language: ui.language.preference().map(str::to_owned),
			notifications_enabled: ui.notifications_enabled,
			auto_update: ui.updates.auto_update,
			update_nightly: ui.updates.nightly,
			notification_options: ui.notification_options,
			show_hidden_channels: ui.show_hidden_channels,
			text_sizes: ui.text_sizes,
			hide_nitro_emojis: ui.hide_nitro_emojis,
			favorite_emoji: ui.favorite_emoji_keys(),
			convert_emoticons: ui.convert_emoticons,
			hide_blocked_messages: ui.hide_blocked_messages,
			hide_ignored_messages: ui.hide_ignored_messages,
			hide_chat_server_tags: ui.hide_chat_server_tags,
			preload_on_hover: ui.preload_on_hover,
			auto_idle: ui.auto_idle,
			hide_title_bar: ui.hide_title_bar,
			message_requests_collapsed: ui.message_requests_collapsed,
			hide_window_decorations: ui.hide_window_decorations,
			custom_title_bar: ui.custom_title_bar,
			gpu_preference: ui.gpu_preference,
			graphics_api: ui.graphics_api,
			steady_refresh_rate: ui.steady_refresh_rate,
			steady_refresh_prompted: ui.steady_refresh_prompted,
			primary_color: ui.primary_color,
			transparency_blur: ui.transparency_blur,
			transparency: ui.transparency,
			blur: ui.blur,
			liquid_glass: ui.liquid_glass,
			voice_noise_suppression: ui.voice_processing.effective().suppression
				!= model::voice_settings::NoiseSuppression::Off,
			voice_processing: Some(ui.voice_processing),
			voice_microphone_quality: ui.voice_microphone_quality,
			voice_changer: ui.voice_changer,
			voice_push_to_talk: ui.voice_push_to_talk,
			confirm_call_switch: !ui.skip_call_switch_confirmation,
			voice_muted: ui.voice_muted,
			voice_deafened: ui.voice_deafened,
			voice_input: ui.voice_input.clone(),
			voice_output: ui.voice_output.clone(),
			input_percent: ui.voice_gain.input_percent,
			output_percent: ui.voice_gain.output_percent,
			keybinds: ui.keybinds.clone(),
			expanded_folders: ui.expanded_folders.clone(),
			user_volumes: ui.voice_user_volume_overrides(),
			muted_users: ui.voice_user_mutes().to_vec(),
			cosmetics: ui.cosmetics,
			image_cache: ui.image_cache,
			low_memory: ui.low_memory,
			time_format: ui.time_format,
			diagnostics_log: ui.diagnostics_log,
			setup_done: !ui.setup_pending,
			network_bypass: ui.network_bypass.clone(),
			grouped_plugins: ui.extensions.grouped().iter().cloned().collect(),
			plugin_bar_left: ui.extensions.bar_left,
			// Safe mode switches everything off for one run without replacing the saved list.
			built_in_plugins: if ui.safe_mode {
				self.current.built_in_plugins.clone()
			} else {
				let ids = ui.built_in_plugin_ids();
				if self.current.built_in_plugins.is_none()
					&& ((!self.loaded && ids.is_empty())
						|| ids == ui::built_in_plugin_default_ids())
				{
					None
				} else {
					Some(ids)
				}
			},
			animations: if ui.safe_mode {
				self.current.animations
			} else {
				let stored = to_stored_animations(ui.animation_settings);
				if self.current.animations.is_none()
					&& stored == local_store::AnimationPreferences::default()
				{
					None
				} else {
					Some(stored)
				}
			},
			spotify_island: if ui.safe_mode {
				self.current.spotify_island
			} else {
				let stored = to_stored_spotify_island(ui.spotify.settings);
				if self.current.spotify_island.is_none()
					&& stored == local_store::SpotifyIslandPreferences::default()
				{
					None
				} else {
					Some(stored)
				}
			},
			lyrics: if ui.safe_mode {
				self.current.lyrics
			} else {
				stored_lyrics(ui.spotify_lyrics)
			},
			timezones: if ui.safe_mode {
				self.current.timezones
			} else {
				local_store::TimezonePreferences {
					show_in_messages: ui.timezones.settings.show_in_messages,
				}
			},
			// The cover choice and the window picture are one setting: whichever source is
			// live now is the one written back.
			theme_cover_background: match &background.source {
				ui::background::Source::ThemeCover { theme } => Some(theme.clone()),
				_ => None,
			},
			background: stored_background(&background),
			translate_target_language: (ui.translate.target_language
				!= ui::translate::TARGET_LANGUAGES[0])
				.then(|| ui.translate.target_language.clone()),
			// The remembered channel is written by the host when a call connects or is left;
			// carrying the current value keeps this frame from overwriting it.
			voice_rejoin: local_store::VoiceRejoinPreferences {
				last_channel: self.current.voice_rejoin.last_channel.clone(),
				start_muted: !ui.voice_rejoin_start_unmuted,
			},
			blur_nsfw_reveal_on_hover: (!ui.nsfw.reveal_on_hover).then_some(false),
			built_in_plugins_revision: self.current.built_in_plugins_revision,
		};
		// A list this build writes already knows its defaults; safe mode and the untouched
		// default list leave the saved revision alone.
		if !ui.safe_mode && value.built_in_plugins.is_some() {
			value.built_in_plugins_revision = ui::BUILT_IN_PLUGINS_REVISION;
		}
		if value != self.current {
			self.state.touched = true;
			self.state.failed = !value.is_valid();
			if value.is_valid() {
				self.current = value;
				self.state.dirty = true;
			}
		}
	}
	/// Restores saved device preferences, including the opt-in composer conversion.
	pub fn apply(&self, ui: &mut ui::MessagingUi) {
		let value = &self.current;
		ui.language = ui::i18n::Language::from_preference(value.language.as_deref());
		ui::i18n::set_current(ui.language);
		ui.notifications_enabled = value.notifications_enabled;
		ui.updates.auto_update = value.auto_update;
		ui.updates.nightly = value.update_nightly;
		ui.notification_options = value.notification_options;
		ui.show_hidden_channels = value.show_hidden_channels;
		ui.text_sizes = value.text_sizes;
		ui.hide_nitro_emojis = value.hide_nitro_emojis;
		ui.convert_emoticons = value.convert_emoticons;
		ui.hide_blocked_messages = value.hide_blocked_messages;
		ui.hide_ignored_messages = value.hide_ignored_messages;
		ui.hide_chat_server_tags = value.hide_chat_server_tags;
		ui.preload_on_hover = value.preload_on_hover;
		ui.restore_favorite_emoji(value.favorite_emoji.clone());
		ui.auto_idle = value.auto_idle;
		ui.hide_title_bar = value.hide_title_bar;
		ui.message_requests_collapsed = value.message_requests_collapsed;
		ui.hide_window_decorations = value.hide_window_decorations;
		ui.custom_title_bar = value.custom_title_bar;
		ui.gpu_preference = value.gpu_preference;
		ui.graphics_api = value.graphics_api;
		ui.steady_refresh_rate = value.steady_refresh_rate;
		// Like setup below: unreadable preferences must not ask again on every launch.
		ui.steady_refresh_prompted = !self.loaded || value.steady_refresh_prompted;
		ui.primary_color = value.primary_color;
		ui.transparency_blur = value.transparency_blur;
		ui.transparency = value.transparency;
		ui.blur = value.blur;
		ui.liquid_glass = value.liquid_glass;
		ui.voice_processing = value.voice_processing.unwrap_or_else(|| {
			model::voice_settings::VoiceProcessing::from_legacy(value.voice_noise_suppression)
		});
		ui.voice_microphone_quality = value.voice_microphone_quality;
		ui.voice_changer = value.voice_changer.sanitized();
		ui.voice_push_to_talk = value.voice_push_to_talk;
		ui.skip_call_switch_confirmation = !value.confirm_call_switch;
		ui.voice_muted = value.voice_muted;
		ui.voice_deafened = value.voice_deafened;
		ui.voice_input.clone_from(&value.voice_input);
		ui.voice_output.clone_from(&value.voice_output);
		ui.voice_gain.input_percent = value.input_percent;
		ui.voice_gain.output_percent = value.output_percent;
		ui.keybinds = value.keybinds.clone();
		ui.expanded_folders.clone_from(&value.expanded_folders);
		ui.set_voice_user_volume_overrides(&value.user_volumes);
		ui.set_voice_user_mutes(&value.muted_users);
		ui.cosmetics = value.cosmetics;
		ui.image_cache = value.image_cache;
		ui.set_low_memory(value.low_memory);
		ui.time_format = value.time_format;
		ui.diagnostics_log = value.diagnostics_log;
		ui.network_bypass = value.network_bypass.clone();
		ui.network_draft = value.network_bypass.clone();
		ui.extensions
			.set_grouped(value.grouped_plugins.iter().cloned().collect());
		ui.extensions.bar_left = value.plugin_bar_left;
		ui.animation_settings = from_stored_animations(value.animations.unwrap_or_default());
		ui.spotify.settings = from_stored_spotify_island(value.spotify_island.unwrap_or_default());
		ui.timezones.settings.show_in_messages = value.timezones.show_in_messages;
		ui.spotify_lyrics = if ui.safe_mode {
			// Safe mode leaves plugins off for this run without replacing what was saved.
			ui::spotify_lyrics::Settings::default()
		} else {
			restored_lyrics(value.lyrics)
		};
		if ui.safe_mode {
			ui.set_built_in_plugins(Some(&[]));
		} else {
			ui.set_built_in_plugins_migrated(
				value.built_in_plugins.as_deref(),
				value.animations.is_none(),
				value.built_in_plugins_revision,
			);
		}
		// Unreadable preferences fall back to defaults; never nag with setup on every launch.
		ui.setup_pending = self.loaded && !value.setup_done;
		ui::local_time::set_format(ui.time_format, ui.language);
		ui.translate
			.seed_target_language(value.translate_target_language.as_deref());
		ui.voice_rejoin_start_unmuted = !value.voice_rejoin.start_muted;
		ui.nsfw.reveal_on_hover = value.blur_nsfw_reveal_on_hover.unwrap_or(true);
		ui::background::set_style(background_style(value));
	}
}

/// The saved background choices as the UI paints them. A theme cover wins over a file when a
/// hand-edited file sets both, because the theme card is the more deliberate choice.
fn background_style(value: &AppPreferences) -> ui::background::BackgroundStyle {
	let source = match (
		&value.theme_cover_background,
		value.background.image_path.as_str(),
		value.background.bundled.as_deref(),
	) {
		(Some(theme), _, _) if !theme.is_empty() => ui::background::Source::ThemeCover {
			theme: theme.clone(),
		},
		(_, path, _) if !path.is_empty() => {
			ui::background::Source::CustomImage { path: path.into() }
		}
		(_, _, Some(bundled))
			if ui::background::BUNDLED
				.iter()
				.any(|(name, _, _)| *name == bundled) =>
		{
			ui::background::Source::Bundled {
				name: bundled.to_owned(),
			}
		}
		_ => ui::background::Source::None,
	};
	ui::background::BackgroundStyle {
		source,
		opacity: f32::from(value.background.opacity.min(100)) / 100.0,
		fit: match value.background.fit {
			local_store::BackgroundFit::Cover => ui::background::Fit::Cover,
			local_store::BackgroundFit::Contain => ui::background::Fit::Contain,
		},
		area: match value.background.area {
			local_store::BackgroundArea::FullWindow => ui::background::Area::FullWindow,
			local_store::BackgroundArea::ChatOnly => ui::background::Area::ChatOnly,
		},
	}
}

/// The live background choices in the bounded form one preference row keeps.
fn stored_background(
	background: &ui::background::BackgroundStyle,
) -> local_store::BackgroundPreferences {
	local_store::BackgroundPreferences {
		image_path: match &background.source {
			ui::background::Source::CustomImage { path } => path.to_string_lossy().into_owned(),
			_ => String::new(),
		},
		bundled: match &background.source {
			ui::background::Source::Bundled { name } => Some(name.clone()),
			_ => None,
		},
		opacity: (background.opacity() * 100.0).round() as u8,
		fit: match background.fit {
			ui::background::Fit::Cover => local_store::BackgroundFit::Cover,
			ui::background::Fit::Contain => local_store::BackgroundFit::Contain,
		},
		area: match background.area {
			ui::background::Area::FullWindow => local_store::BackgroundArea::FullWindow,
			ui::background::Area::ChatOnly => local_store::BackgroundArea::ChatOnly,
		},
	}
}

fn to_stored_animations(settings: ui::motion::Settings) -> local_store::AnimationPreferences {
	local_store::AnimationPreferences {
		popups: settings.popups,
		highlights: settings.highlights,
		messages: settings.messages,
		reactions: settings.reactions,
		hover: settings.hover,
		pages: settings.pages,
		calls: settings.calls,
		speed_percent: settings.speed_percent,
	}
}

fn from_stored_animations(prefs: local_store::AnimationPreferences) -> ui::motion::Settings {
	ui::motion::Settings {
		popups: prefs.popups,
		highlights: prefs.highlights,
		messages: prefs.messages,
		reactions: prefs.reactions,
		hover: prefs.hover,
		pages: prefs.pages,
		calls: prefs.calls,
		speed_percent: prefs.speed_percent,
	}
}

fn to_stored_spotify_island(
	settings: ui::spotify_island::Settings,
) -> local_store::SpotifyIslandPreferences {
	local_store::SpotifyIslandPreferences {
		accent_from_artwork: settings.accent_source == ui::spotify_island::AccentSource::AlbumArt,
		start_expanded: settings.start_expanded,
		solid_background: settings.background == ui::spotify_island::BackgroundStyle::Solid,
	}
}

fn from_stored_spotify_island(
	prefs: local_store::SpotifyIslandPreferences,
) -> ui::spotify_island::Settings {
	ui::spotify_island::Settings {
		accent_source: if prefs.accent_from_artwork {
			ui::spotify_island::AccentSource::AlbumArt
		} else {
			ui::spotify_island::AccentSource::Theme
		},
		start_expanded: prefs.start_expanded,
		background: if prefs.solid_background {
			ui::spotify_island::BackgroundStyle::Solid
		} else {
			ui::spotify_island::BackgroundStyle::Glass
		},
	}
}

/// `0` off, `1` in the island, `2` at the top of the window.
fn stored_lyrics(settings: ui::spotify_lyrics::Settings) -> local_store::LyricsPreferences {
	local_store::LyricsPreferences {
		enabled: settings.enabled,
		position: match settings.position {
			ui::spotify_lyrics::Position::Off => 0,
			ui::spotify_lyrics::Position::InIsland => 1,
			ui::spotify_lyrics::Position::TopBar => 2,
		},
	}
}

fn restored_lyrics(prefs: local_store::LyricsPreferences) -> ui::spotify_lyrics::Settings {
	ui::spotify_lyrics::Settings {
		enabled: prefs.enabled,
		position: match prefs.position {
			1 => ui::spotify_lyrics::Position::InIsland,
			2 => ui::spotify_lyrics::Position::TopBar,
			_ => ui::spotify_lyrics::Position::Off,
		},
	}
}

pub fn restore_window_geometry(
	window: &winit::window::Window,
	geometry: local_store::WindowGeometry,
) {
	let geometry = saved_window_geometry(geometry);
	let saved_monitor = geometry.position.and_then(|position| {
		window.available_monitors().find(|monitor| {
			let origin = monitor.position();
			let size = monitor.size();
			i64::from(position[0]) >= i64::from(origin.x)
				&& i64::from(position[1]) >= i64::from(origin.y)
				&& i64::from(position[0]) < i64::from(origin.x) + i64::from(size.width)
				&& i64::from(position[1]) < i64::from(origin.y) + i64::from(size.height)
		})
	});
	let position = saved_monitor.as_ref().and(geometry.position);
	let Some(monitor) = saved_monitor
		.or_else(|| window.current_monitor())
		.or_else(|| window.available_monitors().next())
	else {
		return;
	};
	let origin = monitor.position();
	let available = monitor.size();
	if available.width == 0 || available.height == 0 {
		return;
	}
	// Move onto the saved monitor first so Windows applies its DPI change before fitting.
	let movable = window.outer_position().is_ok();
	if let (Some(position), true) = (position, movable) {
		window.set_outer_position(winit::dpi::PhysicalPosition::new(position[0], position[1]));
	}
	let scale_factor = if position.is_some() {
		monitor.scale_factor()
	} else {
		window.scale_factor()
	};
	let inner = window.inner_size();
	let outer = window.outer_size();
	let frame = [
		outer.width.saturating_sub(inner.width),
		outer.height.saturating_sub(inner.height),
	];
	// Wayland may not have reported its configured size before the first frame.
	let requested = winit::dpi::LogicalSize::new(geometry.size[0], geometry.size[1])
		.to_physical::<u32>(scale_factor);
	let minimum = window_minimum(available, frame, scale_factor);
	let position = position.or_else(|| {
		window
			.outer_position()
			.ok()
			.map(|position| [position.x, position.y])
	});
	let (position, size) = fit_window_geometry(
		position.unwrap_or([origin.x, origin.y]),
		[
			requested.width.saturating_add(frame[0]),
			requested.height.saturating_add(frame[1]),
		],
		[origin.x, origin.y],
		[available.width, available.height],
		[
			minimum.width.saturating_add(frame[0]),
			minimum.height.saturating_add(frame[1]),
		],
	);
	let size = winit::dpi::PhysicalSize::new(
		size[0].saturating_sub(frame[0]).max(1),
		size[1].saturating_sub(frame[1]).max(1),
	);
	// A newly smaller display must also be allowed to shrink below the usual minimum.
	window.set_min_inner_size(Some(minimum));
	let _ = window.request_inner_size(size);
	if movable {
		window.set_outer_position(winit::dpi::PhysicalPosition::new(position[0], position[1]));
	}
	// Linux maximizes from the viewport builder. macOS and Windows maximize only after placing the
	// normal geometry, since moving a maximized window resets it.
	if geometry.maximized {
		#[cfg(target_os = "windows")]
		egui_winit::set_maximized(window, true); // Keeps the still-hidden window from flashing.
		#[cfg(target_os = "macos")]
		window.set_maximized(true);
	}
}

/// X11 window managers ignore maximize requests for a window that is not yet shown.
pub fn maximize_after_show(window: &winit::window::Window) -> bool {
	#[cfg(target_os = "linux")]
	{
		use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
		matches!(
			window.window_handle().map(|h| h.as_raw()),
			Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_))
		)
	}
	#[cfg(not(target_os = "linux"))]
	{
		let _ = window;
		false
	}
}

/// The window operations the minimum update needs. The trait lets a regression test present the
/// output's integer scale beside the surface's fractional scale without a real winit window.
pub(crate) trait MinimumWindow {
	fn inner_size(&self) -> winit::dpi::PhysicalSize<u32>;
	fn outer_size(&self) -> winit::dpi::PhysicalSize<u32>;
	fn scale_factor(&self) -> f64;
	fn set_min_inner_size(&self, size: Option<winit::dpi::PhysicalSize<u32>>);
}

impl MinimumWindow for winit::window::Window {
	fn inner_size(&self) -> winit::dpi::PhysicalSize<u32> {
		winit::window::Window::inner_size(self)
	}

	fn outer_size(&self) -> winit::dpi::PhysicalSize<u32> {
		winit::window::Window::outer_size(self)
	}

	fn scale_factor(&self) -> f64 {
		winit::window::Window::scale_factor(self)
	}

	fn set_min_inner_size(&self, size: Option<winit::dpi::PhysicalSize<u32>>) {
		winit::window::Window::set_min_inner_size(self, size);
	}
}

/// The monitor data the minimum needs. The scale stays visible so the regression test can show
/// that the output's integer scale is not the one winit applies.
pub(crate) trait MinimumMonitor {
	fn size(&self) -> winit::dpi::PhysicalSize<u32>;

	/// The output's integer scale. The minimum ignores it because winit converts with the
	/// surface's scale; the regression test sets it so a revert to the monitor scale fails.
	#[allow(dead_code)]
	fn scale_factor(&self) -> f64;
}

impl MinimumMonitor for winit::monitor::MonitorHandle {
	fn size(&self) -> winit::dpi::PhysicalSize<u32> {
		winit::monitor::MonitorHandle::size(self)
	}

	fn scale_factor(&self) -> f64 {
		winit::monitor::MonitorHandle::scale_factor(self)
	}
}

pub(crate) fn update_window_minimum(
	window: &impl MinimumWindow,
	monitor: &impl MinimumMonitor,
	applied: &mut Option<winit::dpi::PhysicalSize<u32>>,
) {
	let available = monitor.size();
	if available.width == 0 || available.height == 0 {
		return;
	}
	let inner = window.inner_size();
	let outer = window.outer_size();
	// The minimum is physical in the window's own scale space, because winit converts it back to
	// surface coordinates with the window's scale factor. Wayland fractional scaling reports the
	// output's integer scale (e.g. 2) separately from the surface's fractional scale (e.g. 1.1),
	// so using the monitor's would turn a 600x520 point minimum into 1091x945 and stop tiling.
	let minimum = window_minimum(
		available,
		[
			outer.width.saturating_sub(inner.width),
			outer.height.saturating_sub(inner.height),
		],
		window.scale_factor(),
	);
	// Windows applies a minimum synchronously and invalidates the whole window, so a redundant
	// call forces a frame; this runs whenever the window rectangle changes, including a drag.
	if *applied == Some(minimum) {
		return;
	}
	window.set_min_inner_size(Some(minimum));
	*applied = Some(minimum);
}

/// The user's own window placement while a plugin sizes the window: a start screen's `window`
/// while that screen shows, otherwise the shown interface layout's `size`.
#[derive(Default)]
pub struct PluginWindowSize {
	/// The placement from before the first plugin size took over.
	normal: Option<Placement>,
	/// The plugin size last applied, in logical pixels.
	applied: Option<winit::dpi::LogicalSize<u32>>,
	/// The monitor size and window scale that size was clamped and centred for; a
	/// different display invalidates `applied` so an unchanged request re-applies.
	display: (Option<winit::dpi::PhysicalSize<u32>>, f64),
}

#[derive(Clone, Copy)]
struct Placement {
	/// The user's own normal size; absent when none was ever saved, so restore only
	/// re-maximizes.
	size: Option<winit::dpi::PhysicalSize<u32>>,
	position: Option<winit::dpi::PhysicalPosition<i32>>,
	maximized: bool,
}

impl PluginWindowSize {
	/// Whether a plugin sizes the window: its placement is not saved and the usual minimum
	/// size waits until the user's own placement returns.
	pub fn active(&self) -> bool {
		self.normal.is_some()
	}

	/// Gives the window the logical size a plugin asks for, clamped to its monitor and
	/// centered there, again whenever the request changes or the monitor size or scale it
	/// was clamped for does. The user's own size, position and maximized state are kept
	/// from when the first request takes over and restored once none asks. A minimized
	/// window defers takeover until it is restored, and a maximized one never records the
	/// maximized geometry as the user's own: the saved normal placement is restored
	/// instead, and without one restore just re-maximizes.
	pub fn sync(
		&mut self,
		window: &winit::window::Window,
		requested: Option<winit::dpi::LogicalSize<u32>>,
		minimum: &mut Option<winit::dpi::PhysicalSize<u32>>,
		saved: Option<local_store::WindowGeometry>,
	) {
		let Some(requested) = requested else {
			self.applied = None;
			self.display = (None, 0.0);
			let Some(normal) = self.normal.take() else {
				return;
			};
			window.set_min_inner_size(None::<winit::dpi::PhysicalSize<u32>>);
			// The user may have maximized the plugin-sized window; their own placement decides.
			if window.is_maximized() && !normal.maximized {
				window.set_maximized(false);
			}
			if let Some(size) = normal.size {
				let _ = window.request_inner_size(size);
			}
			if let Some(position) = normal.position {
				window.set_outer_position(position);
			}
			// Maximize after placing the normal geometry, which moving a maximized window resets.
			if normal.maximized {
				window.set_maximized(true);
			}
			*minimum = None;
			if let Some(monitor) = window.current_monitor() {
				update_window_minimum(window, &monitor, minimum);
			}
			return;
		};
		let monitor = window.current_monitor().filter(|monitor| {
			let available = monitor.size();
			available.width > 0 && available.height > 0
		});
		// A monitor size or scale change invalidates the applied size, so the clamp,
		// minimum and centring below re-run for an unchanged request on the new display.
		let display = (
			monitor.as_ref().map(|monitor| monitor.size()),
			window.scale_factor(),
		);
		if self.applied == Some(requested) && self.display != display {
			self.applied = None;
		}
		if self.applied == Some(requested) {
			return;
		}
		if window.is_minimized() == Some(true) {
			// Geometry measured while minimized is unusable; take over once restored.
			self.applied = None;
			return;
		}
		self.applied = Some(requested);
		self.display = display;
		if self.normal.is_none() {
			let (size, position) = if window.is_maximized() {
				// Never capture geometry measured while maximized: the saved placement is
				// the user's own normal one; without it restore just re-maximizes.
				let scale = window.scale_factor();
				let size = saved
					.filter(|geometry| geometry.is_valid())
					.map(|geometry| {
						winit::dpi::LogicalSize::new(geometry.size[0], geometry.size[1])
							.to_physical::<u32>(scale)
					});
				let position = saved
					.filter(|geometry| geometry.is_valid())
					.and_then(|geometry| {
						geometry
							.position
							.map(|[x, y]| winit::dpi::PhysicalPosition::new(x, y))
					});
				(size, position)
			} else {
				(Some(window.inner_size()), window.outer_position().ok())
			};
			self.normal = Some(Placement {
				size,
				position,
				maximized: window.is_maximized(),
			});
		}
		if window.is_maximized() {
			window.set_maximized(false);
		}
		let (inner, outer) = (window.inner_size(), window.outer_size());
		let frame = [
			outer.width.saturating_sub(inner.width),
			outer.height.saturating_sub(inner.height),
		];
		let mut size = requested.to_physical::<u32>(window.scale_factor());
		if let Some(monitor) = &monitor {
			let available = monitor.size();
			size.width = size
				.width
				.min(available.width.saturating_sub(frame[0]).max(1));
			size.height = size
				.height
				.min(available.height.saturating_sub(frame[1]).max(1));
		}
		window.set_min_inner_size(Some(size));
		let _ = window.request_inner_size(size);
		if let Some(monitor) = monitor
			&& window.outer_position().is_ok()
		{
			let (origin, available) = (monitor.position(), monitor.size());
			let width = size.width.saturating_add(frame[0]);
			let height = size.height.saturating_add(frame[1]);
			window.set_outer_position(winit::dpi::PhysicalPosition::new(
				origin.x + (available.width.saturating_sub(width) / 2) as i32,
				origin.y + (available.height.saturating_sub(height) / 2) as i32,
			));
		}
	}
}

/// A placement must stay put this long before it is saved; a drag samples a new one per frame.
pub const GEOMETRY_REST_DELAY: std::time::Duration = std::time::Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
	/// The saved placement already matches the sample.
	Saved,
	/// The placement has not yet stayed unchanged for the rest interval.
	Pending,
	/// The placement stayed unchanged for the rest interval and can be saved.
	Commit,
}

/// Saves a window placement only after a full interval without a sampled change.
#[derive(Default)]
pub struct GeometryRest {
	pending: Option<(local_store::WindowGeometry, std::time::Instant)>,
	/// When a frame should sample the pending placement again, as of this frame's observation.
	/// [`Self::begin_frame`] clears it, so a frame that samples nothing cannot re-arm it.
	wake: Option<std::time::Duration>,
}

impl GeometryRest {
	/// Starts a frame's sampling: only an observation in this frame schedules the next wake.
	pub fn begin_frame(&mut self) {
		self.wake = None;
	}
	/// Observe placement at a monotonic time; early frames do not shorten the rest interval.
	pub fn observe(
		&mut self,
		sampled: local_store::WindowGeometry,
		saved: Option<local_store::WindowGeometry>,
		now: std::time::Instant,
	) -> Observation {
		self.wake = None;
		if saved == Some(sampled) {
			self.pending = None;
			return Observation::Saved;
		}
		if let Some((pending, changed_at)) = self.pending
			&& pending == sampled
		{
			let rested = now.saturating_duration_since(changed_at);
			if rested < GEOMETRY_REST_DELAY {
				self.wake = Some(GEOMETRY_REST_DELAY - rested);
				return Observation::Pending;
			}
			self.pending = None;
			return Observation::Commit;
		}
		self.pending = Some((sampled, now));
		self.wake = Some(GEOMETRY_REST_DELAY);
		Observation::Pending
	}
	/// How long until a frame should sample the pending placement again. Every pass of the
	/// observing frame may request it, since a discarded pass's request is ignored.
	pub fn wake(&self) -> Option<std::time::Duration> {
		self.wake
	}
	/// Keep the latest normal placement when a maximize event interrupts its rest interval.
	pub fn maximized_geometry(
		&self,
		saved: Option<local_store::WindowGeometry>,
	) -> local_store::WindowGeometry {
		let normal = self.pending.map(|(geometry, _)| geometry).or(saved);
		local_store::WindowGeometry {
			maximized: true,
			..normal.unwrap_or(local_store::WindowGeometry {
				size: DEFAULT_WINDOW_SIZE,
				position: None,
				maximized: true,
			})
		}
	}

	/// The last sample, for a window that closes or hides before it could rest.
	pub fn take_pending(&mut self) -> Option<local_store::WindowGeometry> {
		self.wake = None;
		self.pending.take().map(|(geometry, _)| geometry)
	}
}

fn window_minimum(
	available: winit::dpi::PhysicalSize<u32>,
	frame: [u32; 2],
	scale_factor: f64,
) -> winit::dpi::PhysicalSize<u32> {
	let minimum = winit::dpi::LogicalSize::new(MIN_WINDOW_SIZE[0], MIN_WINDOW_SIZE[1])
		.to_physical::<u32>(scale_factor);
	winit::dpi::PhysicalSize::new(
		minimum
			.width
			.min(available.width.saturating_sub(frame[0]).max(1)),
		minimum
			.height
			.min(available.height.saturating_sub(frame[1]).max(1)),
	)
}

/// Fit the complete physical outer rectangle, not just its top-left corner.
fn fit_window_geometry(
	mut position: [i32; 2],
	mut size: [u32; 2],
	origin: [i32; 2],
	available: [u32; 2],
	minimum: [u32; 2],
) -> ([i32; 2], [u32; 2]) {
	for axis in 0..2 {
		size[axis] = size[axis].max(minimum[axis]).min(available[axis].max(1));
		let minimum = i64::from(origin[axis]);
		let maximum = (minimum + i64::from(available[axis].max(1)) - i64::from(size[axis]))
			.min(i64::from(i32::MAX));
		position[axis] = i64::from(position[axis]).clamp(minimum, maximum) as i32;
	}
	(position, size)
}

#[cfg(any(test, all(debug_assertions, feature = "demo")))]
#[cfg_attr(test, test)]
pub fn debug_window_geometry_check() {
	use local_store::{LocalStore, WindowGeometry};
	assert_eq!(
		fit_window_geometry([1850, 1000], [3000, 2000], [0, 0], [1920, 1080], [1, 1]),
		([0, 0], [1920, 1080])
	);
	assert_eq!(
		fit_window_geometry([-100, 900], [1200, 800], [-1920, 0], [1920, 1080], [1, 1]),
		([-1200, 280], [1200, 800])
	);
	assert_eq!(
		fit_window_geometry([-1800, 80], [1000, 700], [-1920, 0], [1920, 1080], [1, 1]),
		([-1800, 80], [1000, 700])
	);
	assert_eq!(
		fit_window_geometry([0, 0], [229, 70], [0, 0], [1920, 1080], MIN_WINDOW_SIZE),
		([0, 0], MIN_WINDOW_SIZE)
	);
	assert_eq!(
		fit_window_geometry([0, 0], [229, 70], [0, 0], [560, 480], MIN_WINDOW_SIZE),
		([0, 0], [560, 480])
	);
	let mut random = [0_u8; 16];
	getrandom::fill(&mut random).unwrap();
	let directory = std::env::temp_dir().join(format!("serein-window-geometry-{random:02x?}"));
	std::fs::create_dir(&directory).unwrap();
	let path = directory.join("preferences.sqlite3");
	let store = LocalStore::open(&path).unwrap();
	assert!(store.app_preferences().unwrap().window_geometry.is_none());
	for position in [None, Some([-1920, 80])] {
		let size = winit::dpi::PhysicalSize::new(1800, 1200).to_logical::<u32>(1.5);
		let geometry = WindowGeometry {
			size: [size.width, size.height],
			position,
			maximized: position.is_some(),
		};
		let mut settings = Settings::default();
		settings.current.window_geometry = Some(geometry);
		let mut ui = ui::MessagingUi::default();
		settings.apply(&mut ui);
		ui.notifications_enabled = false;
		settings.observe(&ui);
		assert_eq!(settings.current.window_geometry, Some(geometry));
		store.save_app_preferences(&settings.current).unwrap();
		let reopened = LocalStore::open(&path).unwrap();
		assert_eq!(
			reopened.app_preferences().unwrap().window_geometry,
			Some(geometry)
		);
		for invalid in [
			WindowGeometry {
				size: [0, 800],
				..geometry
			},
			WindowGeometry {
				size: [16385, 800],
				..geometry
			},
			WindowGeometry {
				position: Some([i32::MAX, 0]),
				..geometry
			},
		] {
			settings.current.window_geometry = Some(invalid);
			assert!(store.save_app_preferences(&settings.current).is_err());
		}
		assert_eq!(
			reopened.app_preferences().unwrap().window_geometry,
			Some(geometry)
		);
	}
	// Older records were saved only while not maximized.
	let small: WindowGeometry =
		serde_json::from_str(r#"{"size":[640,480],"position":null}"#).unwrap();
	assert!(!small.maximized);
	let preferences = AppPreferences {
		window_geometry: Some(small),
		..AppPreferences::default()
	};
	store.save_app_preferences(&preferences).unwrap();
	assert_eq!(
		LocalStore::open(&path)
			.unwrap()
			.app_preferences()
			.unwrap()
			.window_geometry,
		Some(small)
	);
	drop(store);
	std::fs::remove_file(path).unwrap();
	std::fs::remove_dir(directory).unwrap();
	println!(
		"Offline window geometry check passed: minimum size, small display, X11 coordinates, native scale, maximized state, older records, preference preservation, SQLite reopen and bounds."
	);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn startup_defaults_do_not_overwrite_pending_saved_preferences() {
		let mut settings = Settings::default();
		let defaults = AppPreferences::default();
		let mut ui = ui::MessagingUi::default();
		ui.notifications_enabled = defaults.notifications_enabled;
		ui.transparency = defaults.transparency;
		ui.blur = defaults.blur;
		ui.preload_on_hover = defaults.preload_on_hover;
		ui.auto_idle = defaults.auto_idle;
		ui.custom_title_bar = defaults.custom_title_bar;
		ui.liquid_glass = defaults.liquid_glass;
		ui.setup_pending = !defaults.setup_done;
		settings.observe(&ui);
		assert!(
			!settings.state.touched,
			"startup defaults must not count as a user edit"
		);
		assert!(!settings.state.dirty);

		settings.current.language = Some("cs".into());
		settings.current.notification_options.current_channel = true;
		settings.current.graphics_api = model::GraphicsApi::OpenGl;
		settings.loaded = true;
		settings.apply(&mut ui);
		ui.native_title_bar_required = true;
		settings.observe(&ui);
		assert_eq!(ui.language, ui::i18n::Language::Czech);
		assert!(ui.notification_options.current_channel);
		assert_eq!(ui.graphics_api, model::GraphicsApi::OpenGl);
		assert!(!ui.hide_title_bar);
		assert!(!settings.current.hide_title_bar);
		assert!(!settings.state.touched);
		assert!(!settings.state.dirty);
		ui.graphics_api = model::GraphicsApi::Vulkan;
		settings.observe(&ui);
		assert_eq!(settings.current.graphics_api, model::GraphicsApi::Vulkan);
		assert!(settings.state.dirty);
	}

	#[test]
	fn collapsed_message_requests_restore_and_track_user_changes() {
		let mut settings = Settings {
			loaded: true,
			..Default::default()
		};
		settings.current.message_requests_collapsed = true;
		let mut ui = ui::MessagingUi::default();
		settings.apply(&mut ui);
		assert!(ui.message_requests_collapsed);
		settings.observe(&ui);
		assert!(!settings.state.dirty);

		ui.message_requests_collapsed = false;
		settings.observe(&ui);
		assert!(!settings.current.message_requests_collapsed);
		assert!(settings.state.dirty);
	}

	#[test]
	fn blocked_and_ignored_filter_restores_and_tracks_user_changes() {
		let mut settings = Settings {
			loaded: true,
			..Default::default()
		};
		settings.current.hide_blocked_messages = true;
		settings.current.hide_ignored_messages = true;
		let mut ui = ui::MessagingUi::default();
		settings.apply(&mut ui);
		assert!(ui.hide_blocked_messages && ui.hide_ignored_messages);
		settings.observe(&ui);
		assert!(!settings.state.dirty);

		ui.hide_ignored_messages = false;
		settings.observe(&ui);
		assert!(settings.current.hide_blocked_messages);
		assert!(!settings.current.hide_ignored_messages);
		assert!(settings.state.dirty);
	}

	#[test]
	fn saved_background_and_translate_language_seed_and_survive_observe() {
		let mut settings = Settings {
			loaded: true,
			..Default::default()
		};
		settings.current.background = local_store::BackgroundPreferences {
			image_path: "/tmp/wall.png".into(),
			bundled: None,
			opacity: 80,
			fit: local_store::BackgroundFit::Contain,
			area: local_store::BackgroundArea::ChatOnly,
		};
		settings.current.translate_target_language = Some("de".into());
		let mut ui = ui::MessagingUi::default();
		settings.apply(&mut ui);
		assert_eq!(ui.translate.target_language, "de");
		assert_eq!(
			ui::background::style().source,
			ui::background::Source::CustomImage {
				path: "/tmp/wall.png".into()
			}
		);
		assert_eq!(ui::background::style().fit, ui::background::Fit::Contain);
		assert_eq!(ui::background::style().area, ui::background::Area::ChatOnly);
		settings.observe(&ui);
		assert!(!settings.state.dirty);
		assert_eq!(settings.current.background.opacity, 80);
		assert_eq!(
			settings.current.translate_target_language.as_deref(),
			Some("de")
		);

		// A theme cover replaces the file, and clearing it leaves no picture at all.
		ui::background::use_theme_cover("synthetic.theme", None);
		settings.observe(&ui);
		assert_eq!(
			settings.current.theme_cover_background.as_deref(),
			Some("synthetic.theme")
		);
		assert!(settings.current.background.image_path.is_empty());
		ui::background::clear();
		ui.translate.seed_target_language(Some("en"));
		settings.observe(&ui);
		assert_eq!(settings.current.theme_cover_background, None);
		assert_eq!(settings.current.translate_target_language, None);
	}

	#[test]
	fn legacy_preferences_without_voice_settings_keep_suppression_disabled() {
		let current: AppPreferences = serde_json::from_str("{}").unwrap();
		assert!(!current.voice_noise_suppression);
		assert!(current.voice_processing.is_none());
		let settings = Settings {
			current,
			..Default::default()
		};
		let mut ui = ui::MessagingUi::default();
		settings.apply(&mut ui);
		assert_eq!(
			ui.voice_processing.effective().suppression,
			model::voice_settings::NoiseSuppression::Off
		);
	}

	struct TestWindow {
		inner: winit::dpi::PhysicalSize<u32>,
		outer: winit::dpi::PhysicalSize<u32>,
		scale: f64,
		minimum: std::cell::Cell<Option<winit::dpi::PhysicalSize<u32>>>,
	}

	impl MinimumWindow for TestWindow {
		fn inner_size(&self) -> winit::dpi::PhysicalSize<u32> {
			self.inner
		}

		fn outer_size(&self) -> winit::dpi::PhysicalSize<u32> {
			self.outer
		}

		fn scale_factor(&self) -> f64 {
			self.scale
		}

		fn set_min_inner_size(&self, size: Option<winit::dpi::PhysicalSize<u32>>) {
			self.minimum.set(size);
		}
	}

	struct TestMonitor {
		size: winit::dpi::PhysicalSize<u32>,
		scale: f64,
	}

	impl MinimumMonitor for TestMonitor {
		fn size(&self) -> winit::dpi::PhysicalSize<u32> {
			self.size
		}

		fn scale_factor(&self) -> f64 {
			self.scale
		}
	}

	#[test]
	fn fractional_surface_scale_keeps_the_minimum_in_points() {
		// Wayland reports the output's integer scale (2) apart from the surface's scale (1.1).
		// The minimum must convert with the surface scale, or winit turns the 600x520 point floor
		// into 1091x945 surface points and a tiled column cannot fit.
		let window = TestWindow {
			inner: winit::dpi::PhysicalSize::new(800, 600),
			outer: winit::dpi::PhysicalSize::new(800, 600),
			scale: 1.1,
			minimum: std::cell::Cell::new(None),
		};
		let monitor = TestMonitor {
			size: winit::dpi::PhysicalSize::new(1920, 1080),
			scale: 2.0,
		};
		let mut applied = None;
		update_window_minimum(&window, &monitor, &mut applied);
		assert_eq!(
			window.minimum.get(),
			Some(winit::dpi::PhysicalSize::new(660, 572))
		);
		assert_eq!(applied, Some(winit::dpi::PhysicalSize::new(660, 572)));
	}

	#[test]
	fn a_collapsed_saved_size_restores_the_default_instead_of_replaying_it() {
		let collapsed = local_store::WindowGeometry {
			size: [124, 149],
			position: Some([16, 168]),
			maximized: false,
		};
		assert_eq!(
			saved_window_geometry(collapsed),
			local_store::WindowGeometry {
				size: DEFAULT_WINDOW_SIZE,
				..collapsed
			}
		);
		let normal = local_store::WindowGeometry {
			size: [1120, 760],
			position: Some([100, 100]),
			maximized: true,
		};
		assert_eq!(saved_window_geometry(normal), normal);
	}

	#[test]
	fn window_geometry_is_saved_only_after_it_rests() {
		let mut rest = GeometryRest::default();
		let now = std::time::Instant::now();
		let placed = local_store::WindowGeometry {
			size: [1120, 760],
			position: Some([100, 100]),
			maximized: false,
		};
		let mut moving = placed;
		for step in 0..8 {
			moving.position = Some([100 + step * 7, 100]);
			assert_eq!(rest.observe(moving, None, now), Observation::Pending);
		}
		assert_eq!(rest.observe(placed, Some(placed), now), Observation::Saved);
		assert_eq!(rest.take_pending(), None);

		assert_eq!(rest.observe(placed, None, now), Observation::Pending);
		assert_eq!(
			rest.observe(placed, None, now + GEOMETRY_REST_DELAY / 2),
			Observation::Pending
		);
		// Every pass of the observing frame may request the wake, so a discarded pass keeps it;
		// the next frame that samples nothing drops it.
		assert_eq!(rest.wake(), Some(GEOMETRY_REST_DELAY / 2));
		assert_eq!(rest.wake(), Some(GEOMETRY_REST_DELAY / 2));
		rest.begin_frame();
		assert_eq!(rest.wake(), None);
		assert_eq!(
			rest.observe(moving, None, now + GEOMETRY_REST_DELAY / 2),
			Observation::Pending
		);
		assert_eq!(
			rest.observe(moving, None, now + GEOMETRY_REST_DELAY),
			Observation::Pending
		);
		// A change restarts the interval, so the wake moves with it.
		assert_eq!(rest.wake(), Some(GEOMETRY_REST_DELAY / 2));
		assert_eq!(
			rest.observe(moving, None, now + GEOMETRY_REST_DELAY * 2),
			Observation::Commit
		);
		assert_eq!(rest.wake(), None);
		assert_eq!(rest.observe(placed, Some(placed), now), Observation::Saved);
		assert_eq!(rest.take_pending(), None);

		assert_eq!(rest.observe(moving, None, now), Observation::Pending);
		let maximized = rest.maximized_geometry(Some(placed));
		assert_eq!(
			maximized,
			local_store::WindowGeometry {
				maximized: true,
				..moving
			}
		);
		assert_eq!(
			rest.observe(maximized, Some(placed), now),
			Observation::Pending
		);
		assert_eq!(rest.maximized_geometry(Some(placed)), maximized);
		assert_eq!(
			rest.observe(maximized, Some(placed), now + GEOMETRY_REST_DELAY),
			Observation::Commit
		);
		assert_eq!(rest.take_pending(), None);
		assert_eq!(rest.observe(moving, None, now), Observation::Pending);
		assert_eq!(rest.take_pending(), Some(moving));
		assert_eq!(rest.take_pending(), None);
	}
}
