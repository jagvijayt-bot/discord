//! Built-in plugins: Vencord-style switches for features the client has natively, so they
//! can be found and turned on without installing a plugin package. An entry either switches
//! on a host interface tweak, a native feature that widgets check by id, or an existing
//! device setting.
use crate::{MessagingUi, design};
use extensions::InterfaceTweak as T;
use std::{collections::BTreeSet, sync::Arc};

const KEY: &str = "built-in-plugins";

pub const ANIMATIONS: &str = "animations";
pub const FAKE_NITRO: &str = "fake-nitro";
pub const MESSAGE_LOGGER: &str = "message-logger";
pub const SHOW_ME_YOUR_NAME: &str = "show-me-your-name";
pub const MEMBER_COUNT: &str = "member-count";
pub const SERVER_INFO: &str = "server-info";
pub const PERMISSIONS_VIEWER: &str = "permissions-viewer";
pub const PERFORMANCE_OVERLAY: &str = "performance-overlay";
pub const NO_REPLY_MENTION: &str = "no-reply-mention";
pub const REVEAL_ALL_SPOILERS: &str = "reveal-all-spoilers";
pub const ALWAYS_ANIMATE: &str = "always-animate";
pub const NO_NITRO_UPSELL: &str = "no-nitro-upsell";
pub const PARTY_MODE: &str = "party-mode";
pub const SPOTIFY_ISLAND: &str = "spotify-island";
const SHOW_HIDDEN_CHANNELS: &str = "show-hidden-channels";

/// Switched on for new installs and for preferences saved before this list existed.
pub const DEFAULTS: [&str; 8] = [
	ANIMATIONS,
	FAKE_NITRO,
	MESSAGE_LOGGER,
	SHOW_ME_YOUR_NAME,
	MEMBER_COUNT,
	SERVER_INFO,
	PERMISSIONS_VIEWER,
	SPOTIFY_ISLAND,
];

/// Most saved ids, so one device preference stays small.
pub const MAX_SAVED: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
	Tweak(T),
	Native,
	/// Stored as its own device preference, which Settings > Chat also edits.
	ShowHiddenChannels,
}

struct Plugin {
	id: &'static str,
	name: &'static str,
	description: &'static str,
	kind: Kind,
}

/// In name order, as Vencord lists them.
const PLUGINS: &[Plugin] = &[
	Plugin {
		id: ALWAYS_ANIMATE,
		name: "AlwaysAnimate",
		description: "Play animated avatars, emoji and GIF artwork even when the pointer is elsewhere.",
		kind: Kind::Native,
	},
	Plugin {
		id: "always-expand-roles",
		name: "AlwaysExpandRoles",
		description: "Show every role on a profile instead of a +N chip.",
		kind: Kind::Tweak(T::ExpandedRoles),
	},
	Plugin {
		id: ANIMATIONS,
		name: "Animations",
		description: "Smooth Apple-style motion across popups & menus, sliding highlights, messages, reactions, hover effects and page transitions.",
		kind: Kind::Native,
	},
	Plugin {
		id: "anonymise-file-names",
		name: "AnonymiseFileNames",
		description: "Give files you upload a random name that keeps the extension.",
		kind: Kind::Tweak(T::AnonymousUploadNames),
	},
	Plugin {
		id: "better-folders",
		name: "BetterFolders",
		description: "Opening a server folder closes the other open folders.",
		kind: Kind::Tweak(T::SingleOpenFolder),
	},
	Plugin {
		id: "better-gif-picker",
		name: "BetterGifPicker",
		description: "The GIF picker opens on your saved GIFs.",
		kind: Kind::Tweak(T::GifFavoritesFirst),
	},
	Plugin {
		id: "better-upload-button",
		name: "BetterUploadButton",
		description: "Clicking the upload button opens the file picker; right-click opens the menu.",
		kind: Kind::Tweak(T::DirectUploadButton),
	},
	Plugin {
		id: "bigger-stream-preview",
		name: "BiggerStreamPreview",
		description: "Hovering someone who is streaming shows a preview twice as large.",
		kind: Kind::Tweak(T::LargeStreamPreview),
	},
	Plugin {
		id: "clear-urls",
		name: "ClearURLs",
		description: "Remove tracking parameters such as utm_ and fbclid from links you send.",
		kind: Kind::Tweak(T::CleanOutgoingLinks),
	},
	Plugin {
		id: "copy-emoji-markdown",
		name: "CopyEmojiMarkdown",
		description: "Right-click an emoji or reaction to copy it as message markup.",
		kind: Kind::Tweak(T::CopyEmojiMarkup),
	},
	Plugin {
		id: FAKE_NITRO,
		name: "FakeNitro",
		description: "Use any server's emoji and stickers without Nitro. Borrowed artwork is sent as an image or named link.",
		kind: Kind::Native,
	},
	Plugin {
		id: "forum-list-view",
		name: "ForumListView",
		description: "Open forums as a list instead of a gallery.",
		kind: Kind::Tweak(T::ForumListView),
	},
	Plugin {
		id: "forum-recent-activity",
		name: "ForumRecentActivity",
		description: "Sort forum posts by recent activity instead of creation date.",
		kind: Kind::Tweak(T::ForumSortByActivity),
	},
	Plugin {
		id: "hide-profile-notes",
		name: "HideProfileNotes",
		description: "Leave your private notes out of profiles. The user menu still edits them.",
		kind: Kind::Tweak(T::HiddenProfileNotes),
	},
	Plugin {
		id: MEMBER_COUNT,
		name: "MemberCount",
		description: "Show how many members are online and in total above the member list.",
		kind: Kind::Native,
	},
	Plugin {
		id: "message-click-actions",
		name: "MessageClickActions",
		description: "Double-click a message to reply, or to edit your own.",
		kind: Kind::Tweak(T::DoubleClickReplyEdit),
	},
	Plugin {
		id: MESSAGE_LOGGER,
		name: "MessageLogger",
		description: "Keep deleted messages in red and show earlier versions of edited messages. Kept for this session only.",
		kind: Kind::Native,
	},
	Plugin {
		id: "no-blocked-messages",
		name: "NoBlockedMessages",
		description: "Leave messages from people you blocked out of conversations.",
		kind: Kind::Tweak(T::HiddenBlockedMessages),
	},
	Plugin {
		id: NO_NITRO_UPSELL,
		name: "NoNitroUpsell",
		description: "Hide the Nitro upgrade hint under your profile banner.",
		kind: Kind::Native,
	},
	Plugin {
		id: "no-pending-count",
		name: "NoPendingCount",
		description: "Hide pending friend and message request counts.",
		kind: Kind::Tweak(T::HiddenRequestCounts),
	},
	Plugin {
		id: "no-profile-themes",
		name: "NoProfileThemes",
		description: "Profiles use your theme's colors instead of each member's profile theme.",
		kind: Kind::Tweak(T::PlainProfiles),
	},
	Plugin {
		id: NO_REPLY_MENTION,
		name: "NoReplyMention",
		description: "Replies start with the author ping off. The @ switch can still turn it back on.",
		kind: Kind::Native,
	},
	Plugin {
		id: "no-typing-animation",
		name: "NoTypingAnimation",
		description: "Typing indicators show still dots.",
		kind: Kind::Tweak(T::StaticTypingIndicator),
	},
	Plugin {
		id: "one-ping-per-dm",
		name: "OnePingPerDM",
		description: "A direct message alerts once until you read it, not for every message.",
		kind: Kind::Tweak(T::OnePingPerDirectMessage),
	},
	Plugin {
		id: PARTY_MODE,
		name: "PartyMode",
		description: "Throw a short confetti burst from the composer every time you send a message.",
		kind: Kind::Native,
	},
	Plugin {
		id: PERFORMANCE_OVERLAY,
		name: "PerformanceOverlay",
		description: "Show frame rate, UI build time and memory use in the bottom-right corner.",
		kind: Kind::Native,
	},
	Plugin {
		id: PERMISSIONS_VIEWER,
		name: "PermissionsViewer",
		description: "Adds View permissions to server menus: what you can do and which role allows it.",
		kind: Kind::Native,
	},
	Plugin {
		id: REVEAL_ALL_SPOILERS,
		name: "RevealAllSpoilers",
		description: "Draw spoilers and spoilered media already revealed, with no per-message click.",
		kind: Kind::Native,
	},
	Plugin {
		id: "reverse-image-search",
		name: "ReverseImageSearch",
		description: "Search an image with Google Lens, Bing, Yandex, TinEye or SauceNAO from its menu.",
		kind: Kind::Tweak(T::ReverseImageSearch),
	},
	Plugin {
		id: "role-color-everywhere",
		name: "RoleColorEverywhere",
		description: "Color user mentions with the member's role color.",
		kind: Kind::Tweak(T::UserMentionRoleColors),
	},
	Plugin {
		id: SERVER_INFO,
		name: "ServerInfo",
		description: "Adds Server info to server menus: owner, creation date, members, channels and roles.",
		kind: Kind::Native,
	},
	Plugin {
		id: SHOW_HIDDEN_CHANNELS,
		name: "ShowHiddenChannels",
		description: "List channels you can't open. Same as Settings > Chat > Show hidden channels.",
		kind: Kind::ShowHiddenChannels,
	},
	Plugin {
		id: SHOW_ME_YOUR_NAME,
		name: "ShowMeYourName",
		description: "Show the account username after a member's nickname in messages.",
		kind: Kind::Native,
	},
	Plugin {
		id: "silent-typing",
		name: "SilentTyping",
		description: "Others don't see that you are typing.",
		kind: Kind::Tweak(T::SilentTyping),
	},
	Plugin {
		id: SPOTIFY_ISLAND,
		name: "Spotify Dynamic Island",
		description: "Live Spotify now-playing Dynamic Island with play/pause, skip, seek, and album art.",
		kind: Kind::Native,
	},
	Plugin {
		id: "typing-tweaks",
		name: "TypingTweaks",
		description: "Color names in the typing indicator by role.",
		kind: Kind::Tweak(T::TypingRoleColors),
	},
];

/// Publishes this frame's switched-on native plugins for [`on`] to read.
pub(crate) fn publish(ctx: &egui::Context, ids: &Arc<BTreeSet<String>>) {
	ctx.data_mut(|data| data.insert_temp(egui::Id::unique(KEY), ids.clone()));
}

/// Whether the built-in plugin `id` is switched on.
pub(crate) fn on(ctx: &egui::Context, id: &str) -> bool {
	ctx.data(|data| {
		data.get_temp::<Arc<BTreeSet<String>>>(egui::Id::unique(KEY))
			.is_some_and(|ids| ids.contains(id))
	})
}

/// Interface tweaks the switched-on plugins ask for.
fn tweaks(ids: &BTreeSet<String>) -> impl Iterator<Item = T> + '_ {
	PLUGINS.iter().filter_map(|plugin| match plugin.kind {
		Kind::Tweak(tweak) if ids.contains(plugin.id) => Some(tweak),
		_ => None,
	})
}

/// Known ids from a saved list; `None` (never saved) gives [`DEFAULTS`]. Unknown and
/// device-setting ids are dropped, so a stale list cannot switch anything else on.
pub fn from_saved(saved: Option<&[String]>) -> BTreeSet<String> {
	let Some(saved) = saved else {
		return DEFAULTS.iter().map(|id| (*id).to_owned()).collect();
	};
	saved
		.iter()
		.filter(|id| {
			PLUGINS
				.iter()
				.any(|plugin| plugin.id == id.as_str() && plugin.kind != Kind::ShowHiddenChannels)
		})
		.take(MAX_SAVED)
		.cloned()
		.collect()
}

/// Restores saved plugin ids and enables the plugins new in 1.0 ([`ANIMATIONS`] and
/// [`SPOTIFY_ISLAND`]) when migrating preferences saved before 1.0 (`include_animations == true`).
pub fn from_saved_migrated(saved: Option<&[String]>, include_animations: bool) -> BTreeSet<String> {
	let mut ids = from_saved(saved);
	if include_animations && saved.is_some() {
		ids.insert(ANIMATIONS.to_owned());
		ids.insert(SPOTIFY_ISLAND.to_owned());
	}
	ids
}

impl MessagingUi {
	/// Restores the saved built-in plugin switches; `None` means the defaults.
	pub fn set_built_in_plugins(&mut self, saved: Option<&[String]>) {
		self.set_built_in_plugins_migrated(saved, false);
	}
	/// Restores saved built-in plugin switches, optionally enabling [`ANIMATIONS`] for
	/// preference files saved before the Animations plugin existed.
	pub fn set_built_in_plugins_migrated(
		&mut self,
		saved: Option<&[String]>,
		include_animations: bool,
	) {
		self.built_in_plugins = Arc::new(from_saved_migrated(saved, include_animations));
		self.refresh_interface_tweaks();
	}
	/// The switched-on built-in plugins, for saving.
	pub fn built_in_plugin_ids(&self) -> Vec<String> {
		self.built_in_plugins.iter().cloned().collect()
	}
	pub fn built_in_on(&self, id: &str) -> bool {
		self.built_in_plugins.contains(id)
	}
	/// Plugin-requested tweaks plus those of switched-on built-in plugins.
	pub(crate) fn refresh_interface_tweaks(&mut self) {
		let mut all = self.plugin_tweaks.clone();
		all.extend(tweaks(&self.built_in_plugins));
		if *self.interface_tweaks != all {
			self.interface_tweaks = Arc::new(all);
		}
	}

	pub(crate) fn plugins_page(&mut self, ui: &mut egui::Ui) {
		let colors = design::palette(ui);
		let query_id = egui::Id::unique("built-in-plugins-query");
		let mut query: String = ui.data(|data| data.get_temp(query_id)).unwrap_or_default();
		let enabled = PLUGINS
			.iter()
			.filter(|plugin| self.plugin_enabled(plugin))
			.count();
		ui.horizontal(|ui| {
			ui.add(
				egui::TextEdit::singleline(&mut query)
					.hint_text("Search plugins")
					.desired_width((ui.available_width() - 120.0).max(120.0)),
			);
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
				ui.label(
					egui::RichText::new(format!("{enabled} of {} on", PLUGINS.len()))
						.size(12.0)
						.color(colors.muted),
				);
			});
		});
		ui.data_mut(|data| data.insert_temp(query_id, query.clone()));
		ui.add_space(8.0);
		let query = query.trim().to_lowercase();
		let matches: Vec<&Plugin> = PLUGINS
			.iter()
			.filter(|plugin| {
				query.is_empty()
					|| plugin.name.to_lowercase().contains(&query)
					|| plugin.description.to_lowercase().contains(&query)
			})
			.collect();
		if matches.is_empty() {
			design::hint(
				ui,
				"No plugin matches your search. Try a Vencord plugin name.",
			);
		} else {
			design::card(ui, |ui| self.plugin_rows(ui, &matches));
		}
		ui.add_space(12.0);
		design::hint(
			ui,
			"Plugin packages are listed below. More built-in features live in Settings > Chat and Appearance.",
		);
		ui.add_space(20.0);
		design::group(ui, "Troubleshooting", |ui| {
			if self.safe_mode {
				design::hint(
					ui,
					"Safe mode is on: plugins, themes and these switches are off for this run. Nothing you saved was changed.",
				);
				if design::button(ui, "Restart normally", design::ButtonKind::Primary).clicked() {
					self.safe_mode_restart = Some(false);
				}
			} else {
				design::hint(
					ui,
					"Something broke after turning a plugin or theme on? Safe mode starts once with all of them off, without changing what you saved.",
				);
				if design::button(ui, "Restart in safe mode", design::ButtonKind::Outline).clicked()
				{
					self.safe_mode_restart = Some(true);
				}
			}
		});
	}

	fn plugin_rows(&mut self, ui: &mut egui::Ui, plugins: &[&Plugin]) {
		for (index, plugin) in plugins.iter().enumerate() {
			if index > 0 {
				design::card_divider(ui);
			}
			let mut on = self.plugin_enabled(plugin);
			if design::switch(ui, plugin.name, Some(plugin.description), &mut on).changed() {
				match plugin.kind {
					Kind::ShowHiddenChannels => self.show_hidden_channels = on,
					Kind::Tweak(_) | Kind::Native => {
						let ids = Arc::make_mut(&mut self.built_in_plugins);
						if on {
							ids.insert(plugin.id.to_owned());
						} else {
							ids.remove(plugin.id);
						}
						self.refresh_interface_tweaks();
					}
				}
			}
			if plugin.id == ANIMATIONS {
				self.animations_plugin_settings(ui, on);
			}
		}
	}

	fn animations_plugin_settings(&mut self, ui: &mut egui::Ui, enabled: bool) {
		let open_id = egui::Id::unique("animations-plugin-settings-open");
		let mut open = ui
			.data(|data| data.get_temp::<bool>(open_id))
			.unwrap_or(false);
		let colors = design::palette(ui);
		ui.add_space(4.0);
		ui.horizontal(|ui| {
			let label = if open {
				"Hide animation settings"
			} else {
				"Animation settings (speed & categories)"
			};
			if ui
				.add(
					egui::Button::new(egui::RichText::new(label).size(12.5).color(colors.accent))
						.frame(false),
				)
				.clicked()
			{
				open = !open;
				ui.data_mut(|data| data.insert_temp(open_id, open));
			}
			if !enabled {
				ui.label(
					egui::RichText::new("Turn Animations on to enable motion.")
						.size(12.0)
						.color(colors.muted),
				);
			}
		});
		let settings = &mut self.animation_settings;
		crate::motion::reveal(
			ui,
			crate::motion::Fx::Popups,
			egui::Id::unique("animations-plugin-settings"),
			open,
			|ui| {
				ui.add_enabled_ui(enabled, |ui| {
					ui.add_space(6.0);
					egui::Frame::new()
						.fill(colors.base.gamma_multiply(0.5))
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(12, 10))
						.show(ui, |ui| {
							let mut speed = settings.speed();
							if design::slider_row(
								ui,
								"Speed",
								Some("0.5x slower, 1.0x normal, 2.0x faster."),
								&mut speed,
								0.5..=2.0,
								"x",
							)
							.changed()
							{
								settings.speed_percent = (speed * 100.0).round().clamp(
									f32::from(crate::motion::Settings::MIN_SPEED_PERCENT),
									f32::from(crate::motion::Settings::MAX_SPEED_PERCENT),
								) as u16;
							}
							design::card_divider(ui);
							design::switch(
								ui,
								"Popups & menus",
								Some(
									"Entrances, exit ghosts, tooltips, dialogs, toasts and media zoom.",
								),
								&mut settings.popups,
							);
							design::card_divider(ui);
							design::switch(
								ui,
								"Sliding highlights",
								Some(
									"Springing channel and settings highlights, rail pills and focus glide.",
								),
								&mut settings.highlights,
							);
							design::card_divider(ui);
							design::switch(
								ui,
								"Messages",
								Some(
									"Incoming message rise, composer bars, typing indicator and search cascade.",
								),
								&mut settings.messages,
							);
							design::card_divider(ui);
							design::switch(
								ui,
								"Reactions",
								Some(
									"Flying reaction arc, chip spring-pop, count roll, bursts and emoji picker cells.",
								),
								&mut settings.reactions,
							);
							design::card_divider(ui);
							design::switch(
								ui,
								"Hover effects",
								Some(
									"Hover wakes, press feedback, switches, sliders and icon micro-motion.",
								),
								&mut settings.hover,
							);
							design::card_divider(ui);
							design::switch(
								ui,
								"Page transitions",
								Some(
									"Conversation and settings fades, launch reveal and theme crossfades.",
								),
								&mut settings.pages,
							);
						});
				});
			},
		);
	}

	fn plugin_enabled(&self, plugin: &Plugin) -> bool {
		match plugin.kind {
			Kind::ShowHiddenChannels => self.show_hidden_channels,
			Kind::Tweak(_) | Kind::Native => self.built_in_plugins.contains(plugin.id),
		}
	}
}

/// A floating bar while safe mode is on, with a way back.
pub(crate) fn safe_mode_bar(ctx: &egui::Context, restart: &mut Option<bool>) {
	let colors = design::palette_for(ctx);
	egui::Area::new(egui::Id::unique("safe-mode-bar"))
		.order(egui::Order::Foreground)
		.anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -16.0))
		.show(ctx, |ui| {
			egui::Frame::new()
				.fill(colors.raised)
				.corner_radius(12)
				.stroke(egui::Stroke::new(1.0, colors.warning))
				.inner_margin(egui::Margin::symmetric(14, 8))
				.show(ui, |ui| {
					ui.horizontal(|ui| {
						ui.label(
							crate::design::semibold(ui, "Safe mode", 13.0).color(colors.warning),
						);
						ui.label(
							egui::RichText::new("Plugins and themes are off for this run.")
								.size(13.0)
								.color(colors.text),
						);
						if design::button(ui, "Restart normally", design::ButtonKind::Primary)
							.clicked()
						{
							*restart = Some(false);
						}
					});
				});
		});
}

/// The account username to show after `shown` when ShowMeYourName is on and the name a
/// message shows is a nickname or display name that differs from it.
pub(crate) fn username_beside(
	ctx: &egui::Context,
	author: &model::User,
	shown: &str,
) -> Option<String> {
	if author.webhook || !on(ctx, SHOW_ME_YOUR_NAME) {
		return None;
	}
	username_for(author.username.as_deref()?, shown)
}

fn username_for(username: &str, shown: &str) -> Option<String> {
	(!username.is_empty() && !username.eq_ignore_ascii_case(shown.trim()))
		.then(|| format!("@{username}"))
}

/// Members online and in total from a member list's top-level groups. Discord leaves the
/// offline group out of large servers' lists, so the total is then unknown.
pub(crate) fn member_counts(groups: &[(String, u64)]) -> (u64, Option<u64>) {
	let online = groups
		.iter()
		.filter(|(id, _)| id != "offline")
		.map(|(_, count)| *count)
		.fold(0u64, u64::saturating_add);
	let total = groups
		.iter()
		.find(|(id, _)| id == "offline")
		.map(|(_, offline)| online.saturating_add(*offline));
	(online, total)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn saved_ids_keep_only_known_plugins_and_missing_lists_use_defaults() {
		assert_eq!(from_saved(None).len(), DEFAULTS.len());
		let saved = vec![
			"silent-typing".to_owned(),
			"not-a-plugin".to_owned(),
			// Kept in its own preference, so a saved copy must not override it.
			SHOW_HIDDEN_CHANNELS.to_owned(),
		];
		assert_eq!(
			from_saved(Some(&saved)),
			["silent-typing".to_owned()].into()
		);
		assert!(from_saved(Some(&[])).is_empty());
	}

	#[test]
	fn animations_migrate_on_for_saved_lists_from_before_it_existed() {
		let saved = vec!["silent-typing".to_owned()];
		let migrated = from_saved_migrated(Some(&saved), true);
		assert!(migrated.contains(ANIMATIONS));
		assert!(
			migrated.contains(SPOTIFY_ISLAND),
			"upgrades from 0.x must get the Spotify island"
		);
		assert!(migrated.contains("silent-typing"));
		// A list saved after these plugins existed keeps the user's own choice.
		let kept = from_saved_migrated(Some(&saved), false);
		assert!(!kept.contains(ANIMATIONS));
		assert!(!kept.contains(SPOTIFY_ISLAND));
		assert!(from_saved_migrated(None, true).contains(ANIMATIONS));
	}

	#[test]
	fn built_in_tweaks_merge_with_plugin_tweaks_and_survive_plugin_updates() {
		let mut view = MessagingUi::default();
		view.set_built_in_plugins(Some(&["silent-typing".to_owned()]));
		view.set_interface_tweaks([T::ExpandedRoles].into());
		assert_eq!(
			*view.interface_tweaks,
			[T::ExpandedRoles, T::SilentTyping].into()
		);
		view.set_interface_tweaks(BTreeSet::new());
		assert_eq!(*view.interface_tweaks, [T::SilentTyping].into());
		view.set_built_in_plugins(Some(&[]));
		assert!(view.interface_tweaks.is_empty());
	}

	#[test]
	fn usernames_show_only_when_the_shown_name_differs() {
		assert_eq!(username_for("m.artin", "Martin"), Some("@m.artin".into()));
		assert_eq!(username_for("martin", "Martin "), None);
		assert_eq!(username_for("", "Martin"), None);
	}

	#[test]
	fn member_counts_add_role_groups_and_need_the_offline_group_for_a_total() {
		let groups = |list: &[(&str, u64)]| -> Vec<(String, u64)> {
			list.iter().map(|(id, n)| ((*id).to_owned(), *n)).collect()
		};
		assert_eq!(
			member_counts(&groups(&[("123", 3), ("online", 10), ("offline", 40)])),
			(13, Some(53))
		);
		assert_eq!(member_counts(&groups(&[("online", 7)])), (7, None));
		assert_eq!(member_counts(&[]), (0, None));
	}
}
