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

## Status summary

Counts below exclude the two internal module entries. The `All` column includes them.

| Status | Public | All |
| --- | ---: | ---: |
| Existing equivalent | 20 | 20 |
| Not started | 289 | 289 |
| Unsupported | 31 | 31 |
| Excluded | 35 | 37 |
| **Total** | **375** | **377** |

## Category summary

Public plugins only. Category is a single best-fit bucket derived from the plugin's
author tags and purpose; it is not upstream data.

| Category | Total | Existing | Not started | Unsupported | Excluded |
| --- | ---: | ---: | ---: | ---: | ---: |
| Accessibility | 8 | 1 | 7 | 0 | 0 |
| Appearance | 44 | 0 | 35 | 6 | 3 |
| Chat | 43 | 0 | 38 | 0 | 5 |
| Developer/Integrations | 16 | 0 | 3 | 12 | 1 |
| Emojis | 24 | 1 | 21 | 0 | 2 |
| Media | 37 | 2 | 24 | 3 | 8 |
| Messages | 36 | 5 | 31 | 0 | 0 |
| Notifications | 23 | 1 | 20 | 1 | 1 |
| Privacy | 13 | 4 | 9 | 0 | 0 |
| Profiles | 18 | 1 | 13 | 0 | 4 |
| Utilities | 83 | 5 | 63 | 6 | 9 |
| Voice | 30 | 0 | 25 | 3 | 2 |

## Existing equivalents

`Existing equivalent` means Serein already ships a matching package or documents the
matching native behavior. It does not mean the Vencord/Equicord plugin was ported.

| Plugin | ID | Serein equivalent |
| --- | --- | --- |
| AlwaysExpandRoles | `always-expand-roles` | Built-in interface tweak: always-expanded roles |
| AnonymiseFileNames | `anonymise-file-names` | `extensions/plugins/anonymise-file-names` |
| WebRichPresence (arRPC) | `ar-rpc` | Built-in Discord IPC and WebSocket RPC servers (README Feature Matrix) |
| BiggerStreamPreview | `bigger-stream-preview` | Built-in interface tweak: larger stream preview |
| CharacterCounter | `character-counter` | `extensions/plugins/offline-composer-tools`, action `character-count` (manual composer panel) |
| ClearURLs | `clear-urls` | `extensions/plugins/clear-urls` |
| CopyEmojiMarkdown | `copy-emoji-markdown` | `extensions/plugins/copy-emoji-markdown` |
| CustomRPC | `custom-rpc` | `extensions/plugins/custom-rpc` |
| MessageClickActions | `message-click-actions` | Built-in interface tweak: double-click to reply or edit (backspace-click delete is not covered) |
| NoBlockedMessages | `no-blocked-messages` | Built-in interface tweak: hidden messages from blocked users |
| NoRPC | `no-rpc` | Built-in: Serein runs no Discord RPC server; its game IPC is opt-in |
| OnePingPerDM | `one-ping-per-dm` | Built-in interface tweak: one alert per direct conversation until read |
| ReplaceGoogleSearch | `replace-google-search` | `extensions/plugins/external-search-tools`, message search/translate actions (fixed provider allowlist) |
| ReverseImageSearch | `reverse-image-search` | `extensions/plugins/reverse-image-search` |
| SilentTyping | `silent-typing` | Built-in behavior: Serein does not emit outgoing typing events |
| TextReplace | `text-replace` | `extensions/plugins/text-commands`, literal replacement rules and tags (no regex or automatic send hook) |
| CustomCommands | `custom-commands` | `extensions/plugins/text-commands`, tag expansion (arbitrary slash-command registration is not covered) |
| Unindent | `unindent` | `extensions/plugins/offline-composer-tools`, action `unindent` (manual composer action) |
| UnitConverter | `unit-converter` | `extensions/plugins/offline-composer-tools`, action `convert-units` (manual composer action) |
| ViewRaw | `view-raw` | `extensions/plugins/view-raw-message` |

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
| 10 | CharacterCounter | Messages | Existing equivalent | `offline-composer-tools` action `character-count` (manual composer panel). |
| 11 | UnitConverter | Utilities | Existing equivalent | `offline-composer-tools` action `convert-units` (manual composer action). |
| 12 | MessageClickActions | Messages | Existing equivalent | Built-in tweak: double-click to reply or edit; backspace-click delete is not covered. |
| 13 | OnePingPerDM | Notifications | Existing equivalent | Built-in tweak: one alert per DM until read. |
| 14 | NoBlockedMessages | Accessibility | Existing equivalent | Built-in tweak: hidden messages from blocked users. |
| 15 | BiggerStreamPreview | Media | Existing equivalent | Built-in tweak: larger stream preview. |
| 16 | SilentTyping | Privacy | Existing equivalent | Built-in: no outgoing typing events are emitted. |
| 17 | MessageLogger | Messages | Not started | Native timeline store can keep edit/delete revisions; needs bounded per-channel storage and UI. |
| 18 | BetterFolders | Appearance | Not started | Native server-folder sidebar in egui; no React or DOM patching. |
| 19 | BetterSettings | Appearance | Not started | Native settings window; Serein already owns the settings surface. |
| 20 | SpotifyControls | Media | Not started | Native Spotify IPC/Web API controls above the account panel; needs credential and network policy. |
| 21 | VoiceMessages | Voice | Not started | Native Opus capture, upload, and inline player; playback exists, recording does not. |
| 22 | ImageZoom | Media | Not started | Extend the existing full-resolution image viewer with wheel zoom and pan. |
| 23 | BlurNSFW | Privacy | Not started | Per-channel media blur with hover reveal in the native timeline. |
| 24 | CallTimer | Voice | Not started | Voice state already has a call start time; render a timer in the voice panel. |
| 25 | TypingIndicator | Notifications | Not started | Typing state exists; add a channel-list indicator. |
| 26 | PlatformIndicators | Appearance | Not started | Presence payload carries client platform; render native icons. |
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
- **Not started**: the behavior is feasible in the native client, but no matching Serein package or native surface was found. No work is claimed.
- **Unsupported**: the mechanism is tied to Discord's web client, DOM/CSS, Electron, React, webpack, devtools, or another surface Serein does not have.
- **Excluded**: policy or trust boundary, such as paid-entitlement bypass, permission or safety-warning bypass, QR-token harvesting, or a third-party service that would receive user content or account data.

`Unsupported` and `Excluded` rows carry a one-line reason in `limitation`. `Not started`
and `Existing equivalent` rows carry `null` there.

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

No Vencord or Equicord plugin has been ported or added by this inventory. The only rows
marked `Existing equivalent` are the 20 pre-existing Serein packages, capability actions,
interface tweaks, or documented native behaviors listed above. Everything marked
`Not started`, `Unsupported`, or `Excluded` has no matching Serein plugin today.

## Native parity batch 1 (2026-12-04)

Two genuine gaps were implemented natively and verified with the UI test suite:

| Plugin | Native change | Verification |
| --- | --- | --- |
| CharacterCounter | The composer shows the typed character count once there is text, with muted/warning/danger colours at 0/75/90% of the send limit. | `cargo test -p ui --lib` (629 passed) |
| ReplyTimestamp | Replied-message previews show `[HH:MM]` when the reply is from the same day, otherwise the date. | Reply-preview UI test updated and passing |

Several shortlist entries were already native and the inventory now records them as
equivalents: pinned DMs, server folders, call timer, attachment zoom/pan, profile
connections and the reply-mention switch. Platform indicators remain partial (phone only),
and MessageLogger/SpotifyControls remain partial because edit revisions and playback
authorization are not implemented.
