# Plugin compatibility inventory

Generated 2026-12-04. Companion data: [`PLUGIN_INVENTORY.json`](PLUGIN_INVENTORY.json).

This inventory covers every plugin directory in Vencord `src/plugins`, Equicord
`src/plugins`, and Equicord's fork-specific plugin root `src/equicordplugins`.
Equicord keeps 207 of its plugins outside `src/plugins`; they are included so the
inventory is not limited to Vencord parity. Forks are deduplicated by normalized
folder name.

## Sources

| Source | Commit | Path | Notes |
| --- | --- | --- | --- |
| Vencord | `4a96887e7ce14119a5f48b5cf13819fc1908ba3b` | `src/plugins` | The local extraction has no `.git`. The zip-comment commit was confirmed: a full `diff -rq` against GitHub's tarball for this commit reported no differences. |
| Equicord | `15a157a7f8b81e3577d21ff71fcd067937b1cefb` | `src/plugins` | Shallow clone of the default branch, 2026-12-03. |
| Equicord | `15a157a7f8b81e3577d21ff71fcd067937b1cefb` | `src/equicordplugins` | Fork-specific plugins. Included in addition to the literal `src/plugins` scope. |

Equicord's `src/plugins` contains 165 public plugin directories, matching Vencord's
upstream set except for `oneko`, `spotifyControls`, and `vencordToolbox`, which are
inventoried as Vencord-only. Equicord's 207 public `src/equicordplugins` directories
are inventoried as Equicord-only.

## Coverage

- 546 plugin directories scanned: 170 Vencord, 167 Equicord `src/plugins`, 209 Equicord `src/equicordplugins`.
- 377 deduplicated entries: 375 public plugins and 2 internal module entries.
- 165 plugins exist in both Vencord and Equicord and carry two source references.
- 3 plugins are Vencord-only; 207 are Equicord-only.
- The six internal `_api`/`_core` directories (two in each root) are collapsed into two
  internal entries, each with three source references.

## Melon built-in controls

Settings → Customization → Plugins lists 33 bundled controls (as of 1.2.0). Native implementations include:

- **PermissionsViewer** and **ServerInfo** expose read-only effective permissions
  and server details from the server menu.
- **ShowMeYourName** shows the username beside the message author’s display name.
- **MemberCount** shows online and total counts in the member list. Voice counts
  and a server tooltip are pending.
- **MessageLogger** (v2) preserves deleted messages and up to eight prior versions of an
  edited message in session memory, with one-click copy of deleted text or full edit history
  and a dedicated session matches section in the search panel.
- **ShowHiddenChannels** displays hidden channels with a lock icon and opens a read-only
  metadata dialog showing the channel topic and roles granted `VIEW_CHANNEL` / `ADMINISTRATOR`
  (never navigates or fetches message history).
- **RelationshipNotifier** (opt-in) raises bounded session alerts when unfriended, removed
  from a group DM, or kicked/banned from a server (`GUILD_DELETE` outages with
  `unavailable: true` are ignored).
- **UserVoiceShow** (on by default) gates voice presence badges across profile cards, member
  lists, and DM rows, and makes DM voice badges clickable to join the active channel.
- **ReadAllNotificationsButton** (opt-in) pins a "Mark All Read" tile directly below Home on
  the server rail.
- **VoiceChatDoubleClick** (on by default) requires a double-click to join a voice channel;
  switching it off enables single-click join.
- **Translate** (opt-in) adds single-message inline translation via
  `https://translate.googleapis.com/translate_a/single` with a target-language picker,
  reversible original/translated toggle, and a bounded memory-only session cache.

## Status summary

Counts below exclude the two internal module entries. The `All` column includes them.

| Status | Public | All |
| --- | ---: | ---: |
| Existing equivalent | 33 | 33 |
| Partially compatible | 14 | 14 |
| Implemented | 3 | 3 |
| Not started | 261 | 261 |
| Unsupported | 29 | 29 |
| Excluded | 35 | 37 |
| **Total** | **375** | **377** |

## Category summary

Public plugins only. Category is a single best-fit bucket derived from the plugin's
author tags and purpose; it is not upstream data.

| Category | Total | Existing | Partial | Implemented | Not started | Unsupported | Excluded |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Accessibility | 8 | 1 | 1 | 0 | 6 | 0 | 0 |
| Appearance | 44 | 4 | 4 | 0 | 28 | 5 | 3 |
| Chat | 43 | 0 | 0 | 0 | 38 | 0 | 5 |
| Developer/Integrations | 16 | 0 | 0 | 0 | 3 | 12 | 1 |
| Emojis | 24 | 2 | 1 | 0 | 19 | 0 | 2 |
| Media | 37 | 4 | 3 | 0 | 20 | 2 | 8 |
| Messages | 36 | 5 | 2 | 2 | 27 | 0 | 0 |
| Notifications | 23 | 4 | 0 | 0 | 17 | 1 | 1 |
| Privacy | 13 | 4 | 0 | 0 | 9 | 0 | 0 |
| Profiles | 18 | 2 | 0 | 0 | 12 | 0 | 4 |
| Utilities | 83 | 6 | 2 | 0 | 60 | 6 | 9 |
| Voice | 30 | 1 | 0 | 0 | 24 | 3 | 2 |

## Native equivalents and implementations

`Existing equivalent` means Serein already ships a matching package or documents the
matching native behavior. `Implemented` means the native behavior was added and has a UI
test. Neither means the Vencord/Equicord plugin was ported.

| Plugin | ID | Serein equivalent |
| --- | --- | --- |
| AlwaysExpandRoles | `always-expand-roles` | Built-in interface tweak: always-expanded roles |
| AnonymiseFileNames | `anonymise-file-names` | `extensions/plugins/anonymise-file-names` |
| BetterFolders | `better-folders` | Native server folders in `crates/ui/src/guild_folders.rs` |
| BetterGifPicker | `better-gif-picker` | `InterfaceTweak::GifFavoritesFirst` opens the GIF tab on saved GIFs (`crates/ui/src/emoji_picker.rs`) |
| BetterSettings | `better-settings` | Native settings modal with sidebar sections and page search (`crates/ui/src/settings.rs`) |
| BiggerStreamPreview | `bigger-stream-preview` | Built-in interface tweak: larger stream preview |
| CallTimer | `call-timer` | Native call elapsed label in `crates/ui/src/voice.rs` |
| CharacterCounter | `character-counter` | Native composer counter; the `character-count` extension action remains available |
| ClearURLs | `clear-urls` | `extensions/plugins/clear-urls` |
| ClientTheme | `client-theme` | Native theme editor with accent and section colours (`crates/ui/src/theme_editor.rs`) |
| CopyEmojiMarkdown | `copy-emoji-markdown` | `extensions/plugins/copy-emoji-markdown` |
| CustomCommands | `custom-commands` | `extensions/plugins/text-commands`, tag expansion (arbitrary slash-command registration is not covered) |
| CustomRPC | `custom-rpc` | `extensions/plugins/custom-rpc` |
| ImageLink | `image-link` | `hide_media_links` can be turned off so standalone image and GIF links stay visible (`crates/ui/src/embeds.rs`) |
| ImageZoom | `image-zoom` | Native attachment viewer with wheel zoom, pan and fit (`crates/ui/src/attachments.rs`) |
| MessageClickActions | `message-click-actions` | Built-in interface tweak: double-click to reply or edit (backspace-click delete is not covered) |
| NoBlockedMessages | `no-blocked-messages` | Built-in interface tweak: hidden messages from blocked users |
| NoPendingCount | `no-pending-count` | `InterfaceTweak::HiddenRequestCounts` hides friend and message request badges and labels (`crates/ui/src/categories.rs`, `crates/ui/src/friends.rs`) |
| NoReplyMention | `no-reply-mention` | Reply composer has a mention switch (`crates/ui/src/lib.rs`) |
| NoRPC | `no-rpc` | Built-in: Serein runs no Discord RPC server; its game IPC is opt-in |
| NoTypingAnimation | `no-typing-animation` | `InterfaceTweak::StaticTypingIndicator` stops the dots animation (`crates/ui/src/typing.rs`) |
| NotificationVolume | `notification-volume` | Notification, ring and PTT sound volume (`crates/ui/src/notification_settings.rs`, `apps/desktop/src/notification_runtime.rs`) |
| OnePingPerDM | `one-ping-per-dm` | Built-in interface tweak: one alert per direct conversation until read |
| PinDMs | `pin-dms` | Native pinned DMs: context menu Pin DM/Unpin, saved on this device, shown in shortcuts (`crates/ui/src/user_menu.rs`, `crates/ui/src/group_menu.rs`, `crates/ui/src/categories.rs`) |
| ReplaceGoogleSearch | `replace-google-search` | `extensions/plugins/external-search-tools`, message search/translate actions (fixed provider allowlist) |
| ReplyTimestamp | `reply-timestamp` | Replied-message previews show `[HH:MM]` on the same day and the date otherwise |
| ReverseImageSearch | `reverse-image-search` | `extensions/plugins/reverse-image-search` |
| SendTimestamps | `send-timestamps` | `@time` picker inserts Discord timestamp syntax (`crates/ui/src/timestamp_picker.rs`) |
| ShowConnections | `show-connections` | Profile cards render connections in `crates/ui/src/profiles.rs` |
| SilentTyping | `silent-typing` | `InterfaceTweak::SilentTyping` suppresses outbound typing indicators (`crates/ui/src/lib.rs`) |
| TextReplace | `text-replace` | `extensions/plugins/text-commands`, literal replacement rules and tags (no regex or automatic send hook) |
| Unindent | `unindent` | `extensions/plugins/offline-composer-tools`, action `unindent` (manual composer action) |
| UnitConverter | `unit-converter` | `extensions/plugins/offline-composer-tools`, action `convert-units` (manual composer action) |
| ViewRaw | `view-raw` | `extensions/plugins/view-raw-message` |
| WebRichPresence (arRPC) | `ar-rpc` | Built-in Discord IPC and WebSocket RPC servers (README Feature Matrix) |

## Highest-value 40

This is a curated parity shortlist, not a ranking derived from the sources. It mixes
plugins with an existing equivalent, high-impact gaps, and representative exclusions.
All 375 public entries, including every reason, are in the JSON.

| # | Plugin | Category | Status | Native approach / limitation |
| ---: | --- | --- | --- | --- |
| 1 | CustomRPC | Utilities | Existing equivalent | `extensions/plugins/custom-rpc`: validated editor with `rich_presence` and `storage`. |
| 2 | TextReplace | Messages | Existing equivalent | `extensions/plugins/text-commands`: literal replacement rules and tags; no regex or automatic send hook. |
| 3 | ViewRaw | Messages | Existing equivalent | `extensions/plugins/view-raw-message`: `selected_message` context action. |
| 4 | ClearURLs | Privacy | Existing equivalent | `extensions/plugins/clear-urls`: activation rewrites outgoing links. |
| 5 | AnonymiseFileNames | Privacy | Existing equivalent | `extensions/plugins/anonymise-file-names`: activation renames staged attachments. |
| 6 | CopyEmojiMarkdown | Emojis | Existing equivalent | `extensions/plugins/copy-emoji-markdown`: emoji and reaction context action. |
| 7 | ReverseImageSearch | Media | Existing equivalent | `extensions/plugins/reverse-image-search`: image context menu. |
| 8 | ReplaceGoogleSearch | Utilities | Existing equivalent | `extensions/plugins/external-search-tools`: configured browser search and translate actions; fixed provider allowlist. |
| 9 | Unindent | Messages | Existing equivalent | `offline-composer-tools` action `unindent` (manual composer action). |
| 10 | CharacterCounter | Messages | Implemented | Native composer counter shows typed length with warning colours; the extension action remains available. |
| 11 | UnitConverter | Utilities | Existing equivalent | `offline-composer-tools` action `convert-units` (manual composer action). |
| 12 | MessageClickActions | Messages | Existing equivalent | Built-in tweak: double-click to reply or edit; backspace-click delete is not covered. |
| 13 | OnePingPerDM | Notifications | Existing equivalent | Built-in tweak: one alert per DM until read. |
| 14 | NoBlockedMessages | Accessibility | Existing equivalent | Built-in tweak: hidden messages from blocked users. |
| 15 | BiggerStreamPreview | Media | Existing equivalent | Built-in tweak: larger stream preview. |
| 16 | SilentTyping | Privacy | Existing equivalent | `InterfaceTweak::SilentTyping` suppresses outbound typing; typing is sent by default. |
| 17 | MessageLogger | Messages | Partially compatible | The built-in MessageLogger control shows deleted messages and up to eight prior versions of edited messages in the session. Revision search, export and persistence across sessions are pending. |
| 18 | BetterFolders | Appearance | Existing equivalent | `crates/ui/src/guild_folders.rs`: native server folders in the guild rail. |
| 19 | BetterSettings | Appearance | Existing equivalent | `crates/ui/src/settings.rs`: native settings modal with sidebar sections and page search. |
| 20 | SpotifyControls | Media | Partially compatible | `apps/desktop/src/spotify.rs`: linked Spotify activity is shown; playback controls are missing. |
| 21 | VoiceMessages | Voice | Not started | Native Opus capture, upload, and inline player; playback exists, recording does not. |
| 22 | ImageZoom | Media | Existing equivalent | `crates/ui/src/attachments.rs`: native viewer with wheel zoom, pan and fit. |
| 23 | BlurNSFW | Privacy | Not started | Per-channel media blur with hover reveal in the native timeline. |
| 24 | CallTimer | Voice | Existing equivalent | `crates/ui/src/voice.rs`: elapsed call label while waiting or connected. |
| 25 | TypingIndicator | Notifications | Not started | Typing state exists; add a channel-list indicator. |
| 26 | PlatformIndicators | Appearance | Partially compatible | `crates/ui/src/profiles.rs`: mobile, desktop and web glyphs; VR, multiple simultaneous icons and message decorations are missing. |
| 27 | ChannelTabs | Utilities | Not started | Native tab strip over the existing channel and navigation model. |
| 28 | MessagePeek | Messages | Not started | DM list already holds last-message data; add preview text and timestamp. |
| 29 | ScheduledMessages | Messages | Not started | Persistent local queue plus the existing send path; needs background wakeup. |
| 30 | CustomSounds | Notifications | Not started | Native sound-pack loader for notification and voice cues. |
| 31 | HideServers | Utilities | Not started | Local guild-list filter persisted in SQLite. |
| 32 | VoiceRejoin | Voice | Not started | Rejoin the saved last voice channel on startup through the existing join path. |
| 33 | Timezones | Profiles | Not started | Timezone lookup from profile data; render in profile and message header. |
| 34 | MarkdownTables | Messages | Not started | Extend the native pulldown-cmark renderer with table support. |
| 35 | ProfileSets | Profiles | Not started | Local presets over the existing profile editor. |
| 36 | SplitLargeMessages | Messages | Not started | Composer-side chunking before the existing send path. |
| 37 | FakeNitro | Emojis | Excluded | Bypasses paid Nitro emoji, sticker, theme, and stream-quality entitlements. |
| 38 | ShowHiddenChannels | Utilities | Excluded | Reveals channels the account cannot access by bypassing permission checks. |
| 39 | ReviewDB | Profiles | Excluded | Sends profile/review data to a third-party service and displays unreviewed user content. |
| 40 | ThemeAttributes | Appearance | Unsupported | Injects CSS data attributes into Discord's web UI; Serein themes use a native schema. |

## Status rules

- **Existing equivalent**: a Serein extension package, capability action, interface tweak, or documented native behavior already covers the core behavior. Partial matches say what is missing.
- **Partially compatible**: a native surface covers part of the behavior; `limitation` names what is missing.
- **Implemented**: the native behavior was added and is covered by a UI test (`CharacterCounter`, `ReplyTimestamp`).
- **Not started**: the behavior is feasible in the native client, but no matching Serein package or native surface was found. No work is claimed.
- **Unsupported**: the mechanism is tied to Discord's web client, DOM/CSS, Electron, React, webpack, devtools, or another surface Serein does not have.
- **Excluded**: policy or trust boundary, such as paid-entitlement bypass, permission or safety-warning bypass, QR-token harvesting, or a third-party service that would receive user content or account data.

`Partially compatible`, `Unsupported` and `Excluded` rows carry a one-line reason in
`limitation`. Existing and implemented rows may also note uncovered edges. "Verified" in
this document means the code path exists in this repository; it does not mean the audit ran
the UI.

## Extraction notes

- Directories were enumerated from the three filesystem roots with directory walks, not
  from a hand-maintained plugin list. No repository code was executed; source text was
  read and parsed as data.
- `name` and `description` come from each plugin's `definePlugin({...})` object. For shared
  plugins, Vencord's upstream definition is used. Equicord renames five plugins and changes
  ten descriptions; those per-fork differences are not duplicated in one entry.
- `options` is the list of top-level keys in `definePluginSettings({...})`, including
  imported settings files where one unambiguous declaration exists. 253 of 375 public
  plugins have at least one option; 122 have `[]`. Two declarations were not extracted:
  `edit-users` declares an empty settings object, and `open-in-app` builds its settings
  from `UrlReplacementRules` at runtime. Option values, types, and defaults are not recorded.
- `default_enabled` is `true` when the source declares `enabledByDefault: true` or
  `required: true`; it is `null` when neither appears. No explicit `false` was observed.
- `category` is derived, not copied: author tags are mapped to the requested buckets with
  purpose-specific overrides. It is a best-fit label.
- Internal `_api` and `_core` entries describe module trees, not user plugins. Their
  descriptions are structural summaries, not upstream plugin descriptions.
- No plugin, description, or option was invented. Every one of the 546 source directories
  maps to an entry; the six internal directories are collapsed into two entries.

## Porting status

No Vencord or Equicord plugin has been ported or added by this inventory. The 33 rows
marked `Existing equivalent` are pre-existing Serein packages, capability actions,
interface tweaks, or documented native behaviors. Two further rows (`CharacterCounter`,
`ReplyTimestamp`) are native implementations added in the first parity batch. `Partially
compatible` rows document the native surface and the missing part; `Not started`,
`Unsupported`, and `Excluded` rows have no matching complete Serein feature today.

## Native parity batch 1 (2026-12-04)

Two genuine gaps were implemented natively and verified with the UI test suite:

| Plugin | Native change | Verification |
| --- | --- | --- |
| CharacterCounter | The composer shows the typed character count once there is text, with muted/warning/danger colours at 0/75/90% of the send limit. | `cargo test -p ui --lib` (629 passed) |
| ReplyTimestamp | Replied-message previews show `[HH:MM]` when the reply is from the same day, otherwise the date. | Reply-preview UI test updated and passing |

Several shortlist entries were already native and the inventory now records them as
equivalents: pinned DMs, server folders, call timer, attachment zoom/pan, profile
connections and the reply-mention switch. Platform indicators remain partial (mobile,
desktop and web glyphs; no VR or multi-icon decorations), and MessageLogger/SpotifyControls
remain partial because edit revisions and playback controls are not implemented.

## Native parity audit 2 (2026-12-04)

This audit checked 43 high-value Vencord/Equicord plugins against the real Serein tree.
`Verified` here means the code path exists in this repository; it does not mean this audit
ran the UI or created a new test. Counts below refer to the JSON status for the audited
entries.

### Verified native equivalents

| Plugin | Status | Serein code path |
| --- | --- | --- |
| AlwaysExpandRoles | Existing equivalent | `crates/ui/src/profiles.rs` (`InterfaceTweak::ExpandedRoles`, `+N` role chip) |
| BetterFolders | Existing equivalent | `crates/ui/src/guild_folders.rs` (native server folders) |
| BetterGifPicker | Existing equivalent | `crates/ui/src/emoji_picker.rs` (`GifFavoritesFirst` opens saved GIFs) |
| BetterSettings | Existing equivalent | `crates/ui/src/settings.rs` (native modal with sidebar sections and page search) |
| CallTimer | Existing equivalent | `crates/ui/src/voice.rs` (`elapsed_label`) |
| ClientTheme | Existing equivalent | `crates/ui/src/theme_editor.rs` (native accent and section colours) |
| ImageLink | Existing equivalent | `crates/ui/src/embeds.rs`, `crates/model/src/reading_preferences.rs` (`hide_media_links` off) |
| ImageZoom | Existing equivalent | `crates/ui/src/attachments.rs` (wheel zoom, pan, fit) |
| NoBlockedMessages | Existing equivalent | `crates/ui/src/timeline.rs` (`InterfaceTweak::HiddenBlockedMessages`) |
| NoPendingCount | Existing equivalent | `crates/ui/src/categories.rs`, `crates/ui/src/friends.rs`, `crates/ui/src/notifications.rs` (`HiddenRequestCounts`) |
| NoReplyMention | Existing equivalent | `crates/ui/src/lib.rs` (`mention_switch` in the reply composer) |
| NoTypingAnimation | Existing equivalent | `crates/ui/src/typing.rs` (`InterfaceTweak::StaticTypingIndicator`) |
| NotificationVolume | Existing equivalent | `crates/ui/src/notification_settings.rs`, `apps/desktop/src/notification_runtime.rs` |
| OnePingPerDM | Existing equivalent | `apps/desktop/src/notification_runtime.rs` (`OnePingPerDirectMessage`) |
| PinDMs | Existing equivalent | `crates/ui/src/user_menu.rs`, `crates/ui/src/group_menu.rs`, `crates/ui/src/categories.rs` |
| SendTimestamps | Existing equivalent | `crates/ui/src/timestamp_picker.rs` (`@time` picker) |
| ShowConnections | Existing equivalent | `crates/ui/src/profiles.rs` (`connection_icons`) |
| SilentTyping | Existing equivalent | `crates/ui/src/lib.rs` (`InterfaceTweak::SilentTyping` suppresses outbound typing) |

### Still missing / partial

| Plugin | Status | Gap / remaining work |
| --- | --- | --- |
| BetterGifAltText | Partially compatible | `crates/ui/src/emoji_picker.rs` labels GIFs by title; no tag or filename-derived alt text. |
| FavoriteEmojiFirst | Partially compatible | `crates/ui/src/emoji_picker.rs` shows a frequent row first, but `:` autocomplete in `crates/ui/src/mentions.rs` stays name-ranked. |
| FixImagesQuality | Partially compatible | `crates/ui/src/avatars/media.rs` requests up to 4096 for the viewer, but chat images stay display-sized; no original-in-chat option. |
| GifPaste | Not started | GIF selection sends immediately (`crates/ui/src/lib.rs`); no insert-link-into-composer path. |
| GifProviderSwitcher | Not started | Klipy is hardcoded (`crates/discord-api/src/lib.rs`, `crates/model/src/gifs.rs`); no Tenor/Giphy selector. |
| HideAttachments (HideMedia) | Not started | Only a global media-link preference exists; no per-message hide action in `crates/ui/src/timeline.rs`. |
| ImageFilename | Partially compatible | `crates/ui/src/attachments.rs` shows filenames in cards and the viewer, but not as an embed/GIF hover tooltip. |
| MemberCount | Partially compatible | The built-in MemberCount control displays online and total counts in the member list. Voice activity counts and the server tooltip are pending. |
| MessageLogger | Partially compatible | The built-in MessageLogger control shows deleted messages and up to eight prior versions of edited messages in the session. Revision search, export and persistence across sessions are pending. |
| NoMosaic | Not started | `crates/ui/src/embeds.rs` groups related image embeds into a gallery; no ungroup switch. |
| NoProfileThemes | Partially compatible | `crates/ui/src/profiles.rs` (`PlainProfiles`) hides all profile themes, including your own. |
| PermissionsViewer | Implemented | The built-in PermissionsViewer control opens effective server permissions from the server menu. Shows permissions available from session data. |
| PlatformIndicators | Partially compatible | `crates/ui/src/profiles.rs` paints mobile, desktop and web glyphs; VR, multiple simultaneous icons and message decorations are missing. |
| QuickMention | Not started | Shift-clicking a member inserts a mention (`crates/ui/src/lib.rs`), but there is no message-action mention button. |
| QuickReply | Not started | `EditLastMessage` exists (`crates/model/src/keybinds.rs`); no Ctrl+Up/Down reply/edit navigation. |
| RevealAllSpoilers | Not started | `crates/ui/src/markdown.rs` and `crates/ui/src/timeline.rs` reveal one spoiler at a time; no bulk reveal. |
| RoleColorEverywhere | Partially compatible | `crates/ui/src/role_names.rs`, `crates/ui/src/markdown.rs` and `crates/ui/src/typing.rs` cover names, mentions, typing and voice; reactor/poll colours and whole-message tint are missing. |
| ServerInfo | Partially compatible | The built-in ServerInfo control opens server creation date, owner, member totals, channel breakdown and role count. Owner and counts depend on loaded session data. The upstream feature list is pending. |
| ShowMeYourName | Partially compatible | The built-in ShowMeYourName control shows the account username beside the displayed message author name. Alternate display modes and other surfaces are pending. |
| ShowHiddenChannels | Excluded | Reveals channels the account cannot access by bypassing permission checks. |
| SilentMessageToggle | Partially compatible | `crates/model/src/message_options.rs` and `crates/discord-api/src/lib.rs` handle `@silent` and `SUPPRESS_NOTIFICATIONS`; no chat-bar toggle button. |
| SpotifyControls | Partially compatible | `apps/desktop/src/spotify.rs` reads and shows linked playback; play/pause/seek controls are missing. |
| StickerPaste | Not started | Sticker selection sends immediately (`crates/ui/src/lib.rs`); no insert-into-composer path. |
| ThemeAttributes | Unsupported | Injects CSS data attributes into Discord's web UI; Serein themes use a native schema. |
| TypingTweaks | Partially compatible | `crates/ui/src/typing.rs` supports role colours through `TypingRoleColors`; avatars and alternative multi-typist formatting are missing. |
