//! Built-in plugins: Vencord-style switches for features the client has natively, so they
//! can be found and turned on without installing a plugin package. An entry either switches
//! on a host interface tweak, a native feature that widgets check by id, or an existing
//! device setting.
use crate::{
	MessagingUi, design,
	extensions_ui::{PLUGIN_CARD, PluginCard, PluginCardIcon, paint_plugin_card},
	icons,
	pill_tabs::{PillTab, pill_tabs},
};
use client_core::State;
use extensions::{ExtensionKind, InterfaceTweak as T};
use std::{collections::BTreeSet, sync::Arc};

const KEY: &str = "built-in-plugins";

pub const ANIMATIONS: &str = "animations";
pub const BLUR_NSFW: &str = "blur-nsfw";
pub const FAKE_NITRO: &str = "fake-nitro";
pub const MARKDOWN_TABLES: &str = "markdown-tables";
pub const MESSAGE_LOGGER: &str = "message-logger";
pub const SHOW_ME_YOUR_NAME: &str = "show-me-your-name";
pub const MEMBER_COUNT: &str = "member-count";
pub const MESSAGE_PEEK: &str = "message-peek";
pub const TYPING_INDICATOR: &str = "typing-indicator";
pub const SERVER_INFO: &str = "server-info";
pub const PERMISSIONS_VIEWER: &str = "permissions-viewer";
pub const PERFORMANCE_OVERLAY: &str = "performance-overlay";
pub const NO_REPLY_MENTION: &str = "no-reply-mention";
pub const REVEAL_ALL_SPOILERS: &str = "reveal-all-spoilers";
pub const ALWAYS_ANIMATE: &str = "always-animate";
pub const NO_NITRO_UPSELL: &str = "no-nitro-upsell";
pub const PARTY_MODE: &str = "party-mode";
pub const SPOTIFY_ISLAND: &str = "spotify-island";
pub const READ_ALL_NOTIFICATIONS_BUTTON: &str = "read-all-notifications-button";
pub const RELATIONSHIP_NOTIFIER: &str = "relationship-notifier";
pub const SPLIT_LARGE_MESSAGES: &str = "split-large-messages";
pub const TRANSLATE: &str = "translate";
pub const TIMEZONES: &str = "timezones";
pub const USER_VOICE_SHOW: &str = "user-voice-show";
pub const VOICE_CHAT_DOUBLE_CLICK: &str = "voice-chat-double-click";
pub const VOICE_REJOIN: &str = "voice-rejoin";
pub const HIDE_SERVERS: &str = "hide-servers";
const SHOW_HIDDEN_CHANNELS: &str = "show-hidden-channels";

/// Switched on for new installs and for preferences saved before this list existed.
pub const DEFAULTS: [&str; 15] = [
	ANIMATIONS,
	FAKE_NITRO,
	MARKDOWN_TABLES,
	MESSAGE_LOGGER,
	MESSAGE_PEEK,
	SHOW_ME_YOUR_NAME,
	MEMBER_COUNT,
	SERVER_INFO,
	PERMISSIONS_VIEWER,
	SPLIT_LARGE_MESSAGES,
	SPOTIFY_ISLAND,
	TYPING_INDICATOR,
	USER_VOICE_SHOW,
	VOICE_CHAT_DOUBLE_CLICK,
	HIDE_SERVERS,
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

impl Plugin {
	fn has_settings(&self) -> bool {
		matches!(
			self.id,
			ANIMATIONS | BLUR_NSFW | SPOTIFY_ISLAND | TRANSLATE | VOICE_REJOIN | TIMEZONES
		)
	}

	/// Card and search text. Brand names stay as written; the BlurNSFW copy is translated.
	fn display_name(&self) -> std::borrow::Cow<'static, str> {
		if self.id == BLUR_NSFW {
			std::borrow::Cow::Owned(crate::i18n::translate("blur-nsfw-plugin-name"))
		} else {
			std::borrow::Cow::Borrowed(self.name)
		}
	}

	fn display_description(&self) -> std::borrow::Cow<'static, str> {
		if self.id == BLUR_NSFW {
			std::borrow::Cow::Owned(crate::i18n::translate("blur-nsfw-plugin-description"))
		} else {
			std::borrow::Cow::Borrowed(self.description)
		}
	}

	fn icon(&self) -> Option<icons::Icon> {
		use icons::Icon;
		Some(match self.id {
			ALWAYS_ANIMATE | ANIMATIONS => Icon::Sparkle,
			BLUR_NSFW | "no-blocked-messages" | REVEAL_ALL_SPOILERS | "silent-typing" => {
				Icon::EyeSlash
			}
			"always-expand-roles" | "role-color-everywhere" => Icon::Crown,
			"friends-since" => Icon::People,
			"anonymise-file-names" => Icon::File,
			"better-folders" => Icon::Folder,
			"better-gif-picker" => Icon::Gif,
			"better-upload-button" => Icon::Attach,
			"bigger-stream-preview" => Icon::Television,
			"clear-urls" => Icon::Link,
			"copy-emoji-markdown" => Icon::Copy,
			FAKE_NITRO => Icon::Smile,
			"forum-list-view" | "forum-recent-activity" => Icon::Forum,
			HIDE_SERVERS => Icon::EyeSlash,
			"hide-profile-notes" | "no-profile-themes" | SHOW_ME_YOUR_NAME => Icon::Profile,
			MARKDOWN_TABLES => Icon::Forum,
			MEMBER_COUNT => Icon::People,
			"message-click-actions" | NO_REPLY_MENTION => Icon::Reply,
			MESSAGE_LOGGER => Icon::Inbox,
			MESSAGE_PEEK => Icon::Inbox,
			NO_NITRO_UPSELL => Icon::Star,
			"no-pending-count" => Icon::AddPeople,
			"no-typing-animation" => Icon::More,
			"one-ping-per-dm" => Icon::Bell,
			PARTY_MODE => Icon::Fire,
			PERFORMANCE_OVERLAY => Icon::ChartBar,
			PERMISSIONS_VIEWER => Icon::Lock,
			"platform-indicators" => Icon::Television,
			READ_ALL_NOTIFICATIONS_BUTTON => Icon::Check,
			RELATIONSHIP_NOTIFIER => Icon::Bell,
			"reverse-image-search" => Icon::Image,
			SERVER_INFO => Icon::Servers,
			SHOW_HIDDEN_CHANNELS => Icon::Hash,
			"silent-message-toggle" => Icon::Bell,
			SPLIT_LARGE_MESSAGES => Icon::Send,
			SPOTIFY_ISLAND => Icon::Spotify,
			TIMEZONES => Icon::Globe,
			TRANSLATE => Icon::Globe,
			"typing-tweaks" => Icon::Pencil,
			TYPING_INDICATOR => Icon::Pencil,
			USER_VOICE_SHOW => Icon::Speaker,
			"view-icons" => Icon::Image,
			VOICE_CHAT_DOUBLE_CLICK => Icon::Speaker,
			VOICE_REJOIN => Icon::Speaker,
			_ => return None,
		})
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PluginFilter {
	#[default]
	All,
	BuiltIn,
	Installed,
	Enabled,
}

impl PluginFilter {
	const ALL: [Self; 4] = [Self::All, Self::BuiltIn, Self::Installed, Self::Enabled];

	fn index(self) -> usize {
		match self {
			Self::All => 0,
			Self::BuiltIn => 1,
			Self::Installed => 2,
			Self::Enabled => 3,
		}
	}

	fn from_index(index: usize) -> Self {
		Self::ALL.get(index).copied().unwrap_or_default()
	}

	fn label(self) -> String {
		crate::i18n::translate(match self {
			Self::All => "forum-tag-filter-all",
			Self::BuiltIn => "plugins-filter-built-in",
			Self::Installed => "plugins-filter-installed",
			Self::Enabled => "extensions-ui-card-body-enabled",
		})
	}
}

#[derive(Clone, Copy)]
enum PluginItem {
	BuiltIn(&'static Plugin),
	Extension(usize),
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
		id: BLUR_NSFW,
		name: "BlurNSFW",
		description: "Pixelate images, GIFs, stickers and video thumbnails in age-restricted channels until you hover or click them.",
		kind: Kind::Native,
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
		id: "friends-since",
		name: "FriendsSince",
		description: "Show the date you became friends on profile cards.",
		kind: Kind::Native,
	},
	Plugin {
		id: "favorite-emoji-first",
		name: "FavoriteEmojiFirst",
		description: "Pin the emoji you star at the top of the picker. Saved on this device, at most 50.",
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
		id: HIDE_SERVERS,
		name: "HideServers",
		description: "Right-click a server or folder to hide it from the rail. Hidden servers still open from links, search and the quick switcher.",
		kind: Kind::Native,
	},
	Plugin {
		id: MARKDOWN_TABLES,
		name: "MarkdownTables",
		description: "Render GitHub-style pipe tables in messages as real tables with aligned columns, borders and zebra rows.",
		kind: Kind::Native,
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
		id: MESSAGE_PEEK,
		name: "MessagePeek",
		description: "Show the latest message under each direct message in the Home list, with a short time.",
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
		id: "platform-indicators",
		name: "PlatformIndicators",
		description: "Show a Desktop, Mobile or Web badge beside direct messages' names.",
		kind: Kind::Native,
	},
	Plugin {
		id: READ_ALL_NOTIFICATIONS_BUTTON,
		name: "Read All Notifications",
		description: "Adds Mark All Read to the inbox, so every unread server and direct message clears in one click.",
		kind: Kind::Native,
	},
	Plugin {
		id: RELATIONSHIP_NOTIFIER,
		name: "Relationship Notifier",
		description: "Tells you in chat when someone removes you as a friend, or removes you from a group or server.",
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
		id: "silent-message-toggle",
		name: "SilentMessageToggle",
		description: "Send messages without notifications from the composer bell.",
		kind: Kind::Native,
	},
	Plugin {
		id: SPLIT_LARGE_MESSAGES,
		name: "SplitLargeMessages",
		description: "Send a long message as a few shorter ones, splitting at paragraphs, lines or spaces and keeping code blocks, mentions and links whole.",
		kind: Kind::Native,
	},
	Plugin {
		id: SPOTIFY_ISLAND,
		name: "Spotify Dynamic Island",
		description: "Live Spotify now-playing Dynamic Island with play/pause, skip, seek, and album art.",
		kind: Kind::Native,
	},
	Plugin {
		id: TIMEZONES,
		name: "Timezones",
		description: "Set a fixed UTC offset for anyone and see their local time on messages and profile cards.",
		kind: Kind::Native,
	},
	Plugin {
		id: TRANSLATE,
		name: "Translate",
		description: "Opt-in translation of messages you pick. Only that message's text goes to translate.googleapis.com, and nothing is saved to disk.",
		kind: Kind::Native,
	},
	Plugin {
		id: TYPING_INDICATOR,
		name: "TypingIndicator",
		description: "Show animated typing dots in server channel lists and on collapsed categories.",
		kind: Kind::Native,
	},
	Plugin {
		id: "typing-tweaks",
		name: "TypingTweaks",
		description: "Color names in the typing indicator by role.",
		kind: Kind::Tweak(T::TypingRoleColors),
	},
	Plugin {
		id: USER_VOICE_SHOW,
		name: "User Voice Show",
		description: "Show which voice channel someone is in, with a click to join them there.",
		kind: Kind::Native,
	},
	Plugin {
		id: VOICE_CHAT_DOUBLE_CLICK,
		name: "Voice Chat Double Click",
		description: "Double-click someone in a voice channel: start a direct call when you're alone, or open their profile otherwise.",
		kind: Kind::Native,
	},
	Plugin {
		id: VOICE_REJOIN,
		name: "Voice Rejoin",
		description: "After the app closes or crashes during a server voice call, rejoin that channel once Discord is ready. Direct and group calls are never rejoined.",
		kind: Kind::Native,
	},
	Plugin {
		id: "view-icons",
		name: "ViewIcons",
		description: "Open full-size profile pictures and banners from a profile card or user menu.",
		kind: Kind::Native,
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
			.map_or_else(|| DEFAULTS.contains(&id), |ids| ids.contains(id))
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

/// The built-in plugin defaults revision this build saves. Bump it, and list the plugins,
/// whenever a release adds a plugin that is on by default.
pub const REVISION: u32 = 1;

/// Plugins that became on by default in 1.4.0 (revision 1).
const NEW_IN_REVISION_1: [&str; 5] = [
	HIDE_SERVERS,
	MARKDOWN_TABLES,
	MESSAGE_PEEK,
	SPLIT_LARGE_MESSAGES,
	TYPING_INDICATOR,
];

/// Restores saved plugin ids and enables the plugins new in 1.0 ([`ANIMATIONS`] and
/// [`SPOTIFY_ISLAND`]) when migrating preferences saved before 1.0 (`include_animations == true`).
/// A saved list from before defaults `revision` 1 also gets the plugins that became on by
/// default in 1.4.0, once; later saves record [`REVISION`] so the owner's choices stick.
pub fn from_saved_migrated(
	saved: Option<&[String]>,
	include_animations: bool,
	revision: u32,
) -> BTreeSet<String> {
	let mut ids = from_saved(saved);
	if include_animations && saved.is_some() {
		ids.insert(ANIMATIONS.to_owned());
		ids.insert(SPOTIFY_ISLAND.to_owned());
	}
	if revision < 1 && saved.is_some() {
		ids.extend(NEW_IN_REVISION_1.iter().map(|id| (*id).to_owned()));
	}
	ids
}

/// Default switched-on built-in plugin IDs in sorted order, matching `MessagingUi::built_in_plugin_ids`.
pub fn default_ids() -> Vec<String> {
	from_saved(None).into_iter().collect()
}

impl MessagingUi {
	/// Restores the saved built-in plugin switches; `None` means the defaults.
	pub fn set_built_in_plugins(&mut self, saved: Option<&[String]>) {
		self.set_built_in_plugins_migrated(saved, false, REVISION);
	}
	/// Restores saved built-in plugin switches, optionally enabling [`ANIMATIONS`] for
	/// preference files saved before the Animations plugin existed, and the 1.4.0 defaults for
	/// lists saved before defaults `revision` 1.
	pub fn set_built_in_plugins_migrated(
		&mut self,
		saved: Option<&[String]>,
		include_animations: bool,
		revision: u32,
	) {
		self.built_in_plugins = Arc::new(from_saved_migrated(saved, include_animations, revision));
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

	pub(crate) fn plugins_page(&mut self, ui: &mut egui::Ui, state: &State) {
		let colors = design::palette(ui);
		self.extensions.toolbar(ui, &colors);
		ui.add_space(10.0);

		let filter_id = egui::Id::unique("plugins-page-filter");
		let mut filter = ui
			.data(|data| data.get_temp::<PluginFilter>(filter_id))
			.unwrap_or_default();
		let labels: Vec<String> = PluginFilter::ALL.iter().map(|tab| tab.label()).collect();
		let tabs: Vec<PillTab<'_>> = labels
			.iter()
			.map(|label| PillTab::new(label.as_str()))
			.collect();
		let total_plugins = PLUGINS.len()
			+ self
				.extensions
				.entries
				.iter()
				.filter(|entry| entry.manifest.kind == ExtensionKind::Plugin)
				.count();
		let enabled_plugins = PLUGINS
			.iter()
			.filter(|plugin| self.plugin_enabled(plugin))
			.count()
			+ self
				.extensions
				.entries
				.iter()
				.filter(|entry| {
					entry.manifest.kind == ExtensionKind::Plugin
						&& (entry.enabled || entry.cleanup_pending)
				})
				.count();
		let enabled_str = enabled_plugins.to_string();
		let total_str = total_plugins.to_string();
		let summary = crate::i18n::translate_args(
			"plugins-enabled-count",
			&[("enabled", &enabled_str), ("total", &total_str)],
		);
		let mut summary_inline = false;
		ui.horizontal(|ui| {
			if let Some(picked) =
				pill_tabs(ui, "plugins-filter", &tabs, Some(filter.index())).picked
			{
				filter = PluginFilter::from_index(picked);
				ui.data_mut(|data| data.insert_temp(filter_id, filter));
			}
			if ui.available_width() >= 96.0 {
				summary_inline = true;
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					ui.label(egui::RichText::new(&summary).size(12.0).color(colors.muted));
				});
			}
		});
		if !summary_inline {
			ui.label(egui::RichText::new(&summary).size(12.0).color(colors.muted));
		}
		ui.add_space(14.0);

		let query = self.extensions.query().trim().to_lowercase();
		let mut items: Vec<PluginItem> = Vec::new();
		if matches!(
			filter,
			PluginFilter::All | PluginFilter::BuiltIn | PluginFilter::Enabled
		) {
			for plugin in PLUGINS {
				if filter == PluginFilter::Enabled && !self.plugin_enabled(plugin) {
					continue;
				}
				if query.is_empty()
					|| plugin.display_name().to_lowercase().contains(&query)
					|| plugin.display_description().to_lowercase().contains(&query)
					|| "melon".contains(&query)
				{
					items.push(PluginItem::BuiltIn(plugin));
				}
			}
		}
		if matches!(
			filter,
			PluginFilter::All | PluginFilter::Installed | PluginFilter::Enabled
		) {
			for (index, entry) in self.extensions.entries.iter().enumerate() {
				if entry.manifest.kind != ExtensionKind::Plugin {
					continue;
				}
				if filter == PluginFilter::Enabled && !(entry.enabled || entry.cleanup_pending) {
					continue;
				}
				if query.is_empty()
					|| [
						&entry.manifest.name,
						&entry.manifest.author,
						&entry.description,
					]
					.into_iter()
					.any(|text| text.to_lowercase().contains(&query))
				{
					items.push(PluginItem::Extension(index));
				}
			}
		}
		items.sort_by(|a, b| {
			let key = |item: &PluginItem| match item {
				PluginItem::BuiltIn(plugin) => (plugin.name, 0u8, plugin.id),
				PluginItem::Extension(index) => {
					let manifest = &self.extensions.entries[*index].manifest;
					(manifest.name.as_str(), 1u8, manifest.id.as_str())
				}
			};
			let (name_a, kind_a, id_a) = key(a);
			let (name_b, kind_b, id_b) = key(b);
			name_a
				.to_ascii_lowercase()
				.cmp(&name_b.to_ascii_lowercase())
				.then_with(|| name_a.cmp(name_b))
				.then_with(|| kind_a.cmp(&kind_b))
				.then_with(|| id_a.cmp(id_b))
		});

		let mut enable = None;
		let mut disable = None;
		let gap = 12.0;
		let columns = if ui.available_width() >= 900.0 {
			3
		} else if ui.available_width() >= 520.0 {
			2
		} else {
			1
		};
		let width = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).max(1.0);
		let placeholder = items.is_empty()
			&& filter == PluginFilter::Installed
			&& self.extensions.catalog_refreshing
			&& query.is_empty();
		if placeholder {
			self.extensions.plugin_placeholder(ui, columns, width, gap);
		} else if items.is_empty() {
			let (icon, title, detail) = if !query.is_empty() {
				(
					icons::Icon::Search,
					"extensions-ui-settings-no-matches",
					"extensions-ui-settings-try-a-different-name-or-creator",
				)
			} else if filter == PluginFilter::Installed {
				(
					icons::Icon::Sparkle,
					"extensions-ui-settings-no-extensions-yet",
					"extensions-ui-settings-refresh-the-catalog-or-import-a-creator-s-package-to",
				)
			} else {
				(
					icons::Icon::Sparkle,
					"plugins-empty-enabled-title",
					"plugins-empty-enabled-detail",
				)
			};
			design::card(ui, |ui| design::empty_state(ui, icon, title, detail));
		} else {
			ui.vertical(|ui| {
				ui.spacing_mut().item_spacing.y = gap;
				for row in items.chunks(columns) {
					let row_rect = egui::Rect::from_min_size(
						ui.cursor().min,
						egui::vec2(ui.available_width(), PLUGIN_CARD),
					);
					if !ui.is_rect_visible(row_rect) {
						ui.allocate_space(row_rect.size());
						continue;
					}
					ui.horizontal_top(|ui| {
						ui.spacing_mut().item_spacing.x = gap;
						for item in row {
							match *item {
								PluginItem::BuiltIn(plugin) => {
									ui.push_id(("built-in", plugin.id), |ui| {
										self.built_in_card(ui, &colors, plugin, width);
									});
								}
								PluginItem::Extension(index) => {
									let entry = self.extensions.entries[index].clone();
									ui.push_id(("extension", &entry.manifest.id), |ui| {
										self.extensions.plugin_card(
											ui,
											&colors,
											&entry,
											width,
											&mut enable,
											&mut disable,
										);
									});
								}
							}
						}
					});
				}
			});
		}

		ui.add_space(16.0);
		design::card(ui, |ui| {
			design::switch(
				ui,
				"extensions-ui-plugin-bar-left",
				None,
				&mut self.extensions.bar_left,
			);
		});
		ui.add_space(12.0);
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
		self.built_in_settings_dialog(ui.ctx());
		self.extensions
			.finish_plugin_frame(ui.ctx(), state, &colors, enable, disable);
	}

	fn built_in_card(
		&mut self,
		ui: &mut egui::Ui,
		colors: &design::Palette,
		plugin: &Plugin,
		width: f32,
	) {
		let on = self.plugin_enabled(plugin);
		let author_line = format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		);
		let origin_label = crate::i18n::translate("plugins-filter-built-in");
		let has_settings = plugin.has_settings();
		let name = plugin.display_name();
		let description = plugin.display_description();
		let outcome = paint_plugin_card(
			ui,
			colors,
			width,
			&PluginCard {
				name: &name,
				author_line: &author_line,
				description: &description,
				description_muted: false,
				icon: plugin
					.icon()
					.map_or(PluginCardIcon::Initial, PluginCardIcon::Glyph),
				origin_label: &origin_label,
				status_chips: &[],
				active: on,
				switched: on,
				switch_enabled: true,
				switch_tooltip: None,
				has_settings,
				clickable: has_settings,
			},
		);
		if outcome.switch_clicked {
			self.set_plugin_enabled(plugin, !on);
		} else if has_settings && (outcome.settings_clicked || outcome.card_clicked) {
			ui.ctx().data_mut(|data| {
				data.insert_temp(
					egui::Id::unique("built-in-plugin-settings-open"),
					Some(plugin.id),
				);
			});
		}
	}

	fn set_plugin_enabled(&mut self, plugin: &Plugin, on: bool) {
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

	fn built_in_settings_dialog(&mut self, ctx: &egui::Context) {
		let open_id = egui::Id::unique("built-in-plugin-settings-open");
		let open = ctx
			.data(|data| data.get_temp::<Option<&'static str>>(open_id))
			.flatten();
		let close = match open {
			Some(ANIMATIONS) => self.animations_settings_dialog(ctx),
			Some(BLUR_NSFW) => self.blur_nsfw_settings_dialog(ctx),
			Some(SPOTIFY_ISLAND) => self.spotify_island_settings_dialog(ctx),
			Some(TRANSLATE) => self.translate_settings_dialog(ctx),
			Some(VOICE_REJOIN) => self.voice_rejoin_settings_dialog(ctx),
			Some(TIMEZONES) => self.timezones_settings_dialog(ctx),
			_ => false,
		};
		if close {
			ctx.data_mut(|data| data.insert_temp::<Option<&'static str>>(open_id, None));
		}
	}

	fn animations_settings_dialog(&mut self, ctx: &egui::Context) -> bool {
		let enabled = self.built_in_on(ANIMATIONS);
		let colors = design::palette_for(ctx);
		let mut close = false;
		let response = crate::dialog::Dialog::new(
			"animations-plugin-settings",
			crate::i18n::translate_args("extensions-ui-settings-title", &[("name", "Animations")]),
		)
		.subtitle(format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(220.0, |ui| {
				if !enabled {
					design::hint(ui, "Turn Animations on to enable motion.");
					ui.add_space(8.0);
				}
				let settings = &mut self.animation_settings;
				ui.add_enabled_ui(enabled, |ui| {
					egui::Frame::new()
						.fill(colors.raised)
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(14, 10))
						.show(ui, |ui| {
							ui.set_width(ui.available_width());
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
							design::card_divider(ui);
							let calls_label = crate::i18n::translate("animations-calls-label");
							let calls_desc = crate::i18n::translate("animations-calls-description");
							design::switch(
								ui,
								&calls_label,
								Some(&calls_desc),
								&mut settings.calls,
							);
						});
				});
			});
			d.footer(|ui| {
				close = crate::dialog::action(
					ui,
					"extensions-ui-show-result-close",
					crate::dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		close || response.close
	}

	fn spotify_island_settings_dialog(&mut self, ctx: &egui::Context) -> bool {
		let enabled = self.built_in_on(SPOTIFY_ISLAND);
		let colors = design::palette_for(ctx);
		let mut close = false;
		let response = crate::dialog::Dialog::new(
			"spotify-island-plugin-settings",
			crate::i18n::translate_args(
				"extensions-ui-settings-title",
				&[("name", "Spotify Dynamic Island")],
			),
		)
		.subtitle(format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(220.0, |ui| {
				if !enabled {
					let hint = crate::spotify_island::text(
						"spotify-island-settings-off",
						"Turn Spotify Dynamic Island on to change these settings.",
					);
					design::hint(ui, &hint);
					ui.add_space(8.0);
				}
				let settings = &mut self.spotify.settings;
				let lyrics = &mut self.spotify_lyrics;
				ui.add_enabled_ui(enabled, |ui| {
					egui::Frame::new()
						.fill(colors.raised)
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(14, 10))
						.show(ui, |ui| {
							ui.set_width(ui.available_width());
							let label = crate::spotify_island::text(
								"spotify-island-accent-from-artwork",
								"Accent from album art",
							);
							let description = crate::spotify_island::text(
								"spotify-island-accent-from-artwork-description",
								"Use colours from the current cover instead of your theme's accent.",
							);
							let mut from_art = settings.accent_source
								== crate::spotify_island::AccentSource::AlbumArt;
							if design::switch(ui, &label, Some(description.as_str()), &mut from_art)
								.changed()
							{
								settings.accent_source = if from_art {
									crate::spotify_island::AccentSource::AlbumArt
								} else {
									crate::spotify_island::AccentSource::Theme
								};
							}
							design::card_divider(ui);
							let label = crate::spotify_island::text(
								"spotify-island-start-expanded",
								"Start expanded",
							);
							let description = crate::spotify_island::text(
								"spotify-island-start-expanded-description",
								"Open the full player when a track starts instead of the compact pill.",
							);
							let mut start_expanded = settings.start_expanded;
							if design::switch(
								ui,
								&label,
								Some(description.as_str()),
								&mut start_expanded,
							)
							.changed()
							{
								settings.start_expanded = start_expanded;
							}
							design::card_divider(ui);
							let label = crate::spotify_island::text(
								"spotify-island-solid-background",
								"Solid background",
							);
							let description = crate::spotify_island::text(
								"spotify-island-solid-background-description",
								"Use an opaque card instead of frosted glass.",
							);
							let mut solid = settings.background
								== crate::spotify_island::BackgroundStyle::Solid;
							if design::switch(ui, &label, Some(description.as_str()), &mut solid)
								.changed()
							{
								settings.background = if solid {
									crate::spotify_island::BackgroundStyle::Solid
								} else {
									crate::spotify_island::BackgroundStyle::Glass
								};
							}
							crate::spotify_lyrics::settings_ui(ui, lyrics);
						});
				});
			});
			d.footer(|ui| {
				close = crate::dialog::action(
					ui,
					"extensions-ui-show-result-close",
					crate::dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		close || response.close
	}

	fn blur_nsfw_settings_dialog(&mut self, ctx: &egui::Context) -> bool {
		let enabled = self.built_in_on(BLUR_NSFW);
		let colors = design::palette_for(ctx);
		let mut close = false;
		let response = crate::dialog::Dialog::new(
			"blur-nsfw-plugin-settings",
			crate::i18n::translate_args("extensions-ui-settings-title", &[("name", "BlurNSFW")]),
		)
		.subtitle(format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(220.0, |ui| {
				ui.add_enabled_ui(enabled, |ui| {
					egui::Frame::new()
						.fill(colors.raised)
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(14, 10))
						.show(ui, |ui| {
							ui.set_width(ui.available_width());
							design::switch(
								ui,
								"blur-nsfw-reveal-on-hover",
								Some("blur-nsfw-reveal-on-hover-description"),
								&mut self.nsfw.reveal_on_hover,
							);
						});
				});
			});
			d.footer(|ui| {
				close = crate::dialog::action(
					ui,
					"extensions-ui-show-result-close",
					crate::dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		close || response.close
	}

	fn translate_settings_dialog(&mut self, ctx: &egui::Context) -> bool {
		let enabled = self.built_in_on(TRANSLATE);
		let language = crate::i18n::current();
		let colors = design::palette_for(ctx);
		let mut close = false;
		let response = crate::dialog::Dialog::new(
			"translate-plugin-settings",
			crate::i18n::translate_args("extensions-ui-settings-title", &[("name", "Translate")]),
		)
		.subtitle(format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(220.0, |ui| {
				ui.add_enabled_ui(enabled, |ui| {
					egui::Frame::new()
						.fill(colors.raised)
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(14, 10))
						.show(ui, |ui| {
							ui.set_width(ui.available_width());
							crate::translate::settings_ui(ui, &mut self.translate, language);
						});
				});
			});
			d.footer(|ui| {
				close = crate::dialog::action(
					ui,
					"extensions-ui-show-result-close",
					crate::dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		close || response.close
	}

	fn voice_rejoin_settings_dialog(&mut self, ctx: &egui::Context) -> bool {
		let enabled = self.built_in_on(VOICE_REJOIN);
		let colors = design::palette_for(ctx);
		let mut close = false;
		let response = crate::dialog::Dialog::new(
			"voice-rejoin-plugin-settings",
			crate::i18n::translate_args(
				"extensions-ui-settings-title",
				&[("name", "Voice Rejoin")],
			),
		)
		.subtitle(format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(220.0, |ui| {
				ui.add_enabled_ui(enabled, |ui| {
					egui::Frame::new()
						.fill(colors.raised)
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(14, 10))
						.show(ui, |ui| {
							ui.set_width(ui.available_width());
							if !enabled {
								design::hint(
									ui,
									&crate::i18n::translate("voice-rejoin-settings-off"),
								);
								ui.add_space(8.0);
							}
							let label = crate::i18n::translate("voice-rejoin-start-muted");
							let hint = crate::i18n::translate("voice-rejoin-start-muted-hint");
							let mut start_muted = !self.voice_rejoin_start_unmuted;
							if design::switch(ui, &label, Some(&hint), &mut start_muted).changed() {
								self.voice_rejoin_start_unmuted = !start_muted;
							}
						});
				});
			});
			d.footer(|ui| {
				close = crate::dialog::action(
					ui,
					"extensions-ui-show-result-close",
					crate::dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		close || response.close
	}

	fn timezones_settings_dialog(&mut self, ctx: &egui::Context) -> bool {
		let enabled = self.built_in_on(TIMEZONES);
		let colors = design::palette_for(ctx);
		let mut close = false;
		let response = crate::dialog::Dialog::new(
			"timezones-plugin-settings",
			crate::i18n::translate_args("extensions-ui-settings-title", &[("name", "Timezones")]),
		)
		.subtitle(format!(
			"{} Melon",
			crate::i18n::translate("extensions-ui-card-body-by")
		))
		.width(520.0)
		.show(ctx, |d| {
			d.scroll(220.0, |ui| {
				if !enabled {
					design::hint(ui, &crate::i18n::translate("timezones-settings-off"));
					ui.add_space(8.0);
				}
				let settings = &mut self.timezones.settings;
				ui.add_enabled_ui(enabled, |ui| {
					egui::Frame::new()
						.fill(colors.raised)
						.stroke(egui::Stroke::new(1.0, colors.border))
						.corner_radius(10)
						.inner_margin(egui::Margin::symmetric(14, 10))
						.show(ui, |ui| {
							ui.set_width(ui.available_width());
							let label = crate::i18n::translate("timezones-show-in-messages");
							let detail =
								crate::i18n::translate("timezones-show-in-messages-detail");
							design::switch(
								ui,
								&label,
								Some(detail.as_str()),
								&mut settings.show_in_messages,
							);
						});
				});
			});
			d.footer(|ui| {
				close = crate::dialog::action(
					ui,
					"extensions-ui-show-result-close",
					crate::dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		close || response.close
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
		let migrated = from_saved_migrated(Some(&saved), true, REVISION);
		assert!(migrated.contains(ANIMATIONS));
		assert!(
			migrated.contains(SPOTIFY_ISLAND),
			"upgrades from 0.x must get the Spotify island"
		);
		assert!(migrated.contains("silent-typing"));
		// A list saved after these plugins existed keeps the user's own choice.
		let kept = from_saved_migrated(Some(&saved), false, REVISION);
		assert!(!kept.contains(ANIMATIONS));
		assert!(!kept.contains(SPOTIFY_ISLAND));
		assert!(from_saved_migrated(None, true, REVISION).contains(ANIMATIONS));
	}

	#[test]
	fn plugins_new_in_1_4_switch_on_once_for_lists_saved_before_them() {
		let saved = vec!["silent-typing".to_owned()];
		let upgraded = from_saved_migrated(Some(&saved), false, 0);
		for id in NEW_IN_REVISION_1 {
			assert!(upgraded.contains(id), "1.3.0 upgrades must get {id}");
			assert!(
				DEFAULTS.contains(&id),
				"{id} must also be a fresh-install default"
			);
		}
		assert!(upgraded.contains("silent-typing"));
		// After 1.4.0 saved the list, switching one off sticks.
		let kept = from_saved_migrated(Some(&saved), false, REVISION);
		assert!(NEW_IN_REVISION_1.iter().all(|id| !kept.contains(*id)));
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
