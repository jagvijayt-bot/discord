# Melon Discord — full-client checklist audit and 1.5 roadmap

**Date:** 2026-12-09
**Code state:** `fbb7567` (`feat: Melon Discord 1.3.0`) in the `serein` worktree.
**Method:** read-only source and documentation audit. Every status below is based on a code path
that was found (or not found) in the repository, not on the feature's name. No live Discord
account, network call, microphone or camera was used. "Done" means the code path exists and is
wired into the UI; it does **not** mean Discord's service accepts it, because many normal-account
routes here are unofficial.

**Status legend**

| Status | Meaning |
| --- | --- |
| **Done** | Implemented end to end; main file given. |
| **Partial** | Exists but is missing a stated piece; the missing piece is named. |
| **Partial (1.4.0)** | Being built for 1.4.0; counted as Partial in the totals. |
| **Missing** | No code path found. |
| **Skip** | Should not be built (registration/deletion, money or billing, Nitro management, Orbs/Quests, Family Center, private-endpoint reporting, or anything that bypasses Discord's restrictions). Reason given. |

**1.4.0 in-progress map.** These eleven items are counted as Partial and tagged in the sections:
right-click bot Apps everywhere (17), voice changer (6), RAM budget / low memory mode (22),
message peek in DMs (13), typing dots in channel list (2), BlurNSFW (20), markdown tables (2),
hide servers (4, note only), voice rejoin (6, note only), split large messages (2, note only),
timezones (2, note only).

---

## 1. Summary

Counts are per checklist section, in checklist order. `Partial` includes `1.4.0` items.

| # | Section | Items | Done | Partial | Missing | Skip |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Accounts and authentication | 16 | 6 | 3 | 3 | 4 |
| 2 | Messaging | 38 | 33 | 3 | 2 | 0 |
| 3 | DMs and friends | 20 | 17 | 2 | 1 | 0 |
| 4 | Servers and navigation | 24 | 16 | 4 | 4 | 0 |
| 5 | Channel types | 22 | 17 | 2 | 3 | 0 |
| 6 | Voice chat | 30 | 18 | 5 | 7 | 0 |
| 7 | Video and screen share | 21 | 13 | 3 | 5 | 0 |
| 8 | Profiles | 22 | 19 | 3 | 0 | 0 |
| 9 | Presence and activities | 16 | 11 | 2 | 3 | 0 |
| 10 | Server administration | 31 | 25 | 0 | 6 | 0 |
| 11 | Community and moderation | 24 | 3 | 0 | 19 | 2 |
| 12 | Search | 19 | 17 | 2 | 0 | 0 |
| 13 | Notifications | 19 | 11 | 3 | 5 | 0 |
| 14 | Appearance | 18 | 13 | 2 | 2 | 1 |
| 15 | Accessibility | 12 | 6 | 3 | 3 | 0 |
| 16 | Keyboard shortcuts | 17 | 11 | 2 | 4 | 0 |
| 17 | Bots and applications | 19 | 10 | 4 | 4 | 1 |
| 18 | Nitro and premium | 18 | 1 | 3 | 0 | 14 |
| 19 | Shop and discovery | 10 | 1 | 1 | 3 | 5 |
| 20 | Privacy and security | 17 | 6 | 3 | 5 | 3 |
| 21 | Desktop integration | 22 | 16 | 2 | 4 | 0 |
| 22 | Client extras | 26 | 9 | 8 | 9 | 0 |
| | **Total** | **461** | **279** | **60** | **92** | **30** |

**Read this table correctly.** Melon is a strong messaging/voice client with thin community and
server-control surfaces. The biggest clusters of Missing are not basic chat: they are
(1) community administration (AutoMod, events, welcome screens, self-assign roles), (2) app
ecosystem (directory, authorized apps, Activities), (3) notification history (inbox/mentions
inbox), and (4) desktop shell features (multi-window, overlay, crash reporting). Several of the
Missing items are deliberately out of scope (Skip), but 92 are legitimate gaps.

Performance targets are summarised separately in §5.

---

## 2. Per-section audit

### 2.1 Accounts and authentication

| Item | Status | Evidence / gap |
| --- | --- | --- |
| email/password login | **Done** | `apps/desktop/src/native_login.rs`, `crates/discord-api/src/login.rs`; hosted Discord login also available. |
| QR login | **Partial** | `apps/desktop/src/native_login.rs` (`QrWorker`), `crates/discord-gateway/src/remote_auth.rs`; implemented, but live exchange is rejected with code `20042` (`KNOWN_ISSUES.md` KI-001). |
| 2FA | **Done** | `native_login.rs` MFA stage (TOTP, SMS, backup codes, method switching). |
| passkeys/security keys | **Partial** | Only through the hosted webview (`crates/platform/src/login*.rs`); passkey path fails inside WKWebView (KI-002). No native passkey flow. |
| account registration | **Skip** | Discord account creation belongs to Discord's own registration page and email flow; a client must not automate it. |
| account recovery | **Skip** | Email-link recovery handled by Discord's account portal; no API and no safe client path. |
| email/phone verification | **Missing** | No verification UI. `crates/ui/src/verification.rs` is server-membership/invite verification, not account email/phone verification. |
| account switcher | **Done** | `crates/ui/src/account_menu.rs`, `apps/desktop/src/sign_in.rs`; serial switch with saved-account roster (max 8). |
| multiple account sessions | **Partial** | Roster and switching exist, but one `client-core::State`/gateway at a time (KI-008); no simultaneous online accounts. |
| session management | **Missing** | No `/auth/sessions` calls or UI to list/revoke login sessions. |
| connected devices | **Missing** | No connected-device list (`/auth/sessions`/devices) in `crates/discord-api` or UI. |
| password management | **Skip** | Changing a password requires Discord's account portal and current-password/email confirmation; not a client feature. |
| account disabling/deletion | **Skip** | Destructive account actions belong to Discord's own account portal. |
| secure credential storage | **Done** | `crates/platform/src/login_keyring.rs`, `apps/desktop/src/credentials.rs`; OS keychain per account, bounded plaintext fallback when no store exists. |
| automatic session restoration | **Done** | `apps/desktop/src/sign_in.rs`, `apps/desktop/src/credentials.rs`, startup handoff in `apps/desktop/src/main.rs`. |
| CAPTCHA/verification interfaces | **Done** | `crates/platform/src/captcha.rs` (and Linux variant), `native_login.rs` captcha stage, invite verification UI. |

### 2.2 Messaging

| Item | Status | Evidence / gap |
| --- | --- | --- |
| send/edit/delete | **Done** | `crates/client-core/src/message_actions.rs`, `crates/ui/src/timeline.rs`. Split-large-messages is 1.4.0 work. |
| replies and mentions | **Done** | `crates/client-core/src/replies.rs`, `crates/ui/src/mentions.rs`. |
| forwarding | **Done** | `crates/ui/src/forwarding.rs`, `crates/client-core/src/forwarding.rs`. |
| reactions | **Done** | `crates/ui/src/reactions.rs`, `crates/client-core/src/reactions.rs`. |
| super reactions | **Partial** | Incoming `me_burst` renders (`crates/model/src/reactions.rs`), but no send path for burst reactions (Nitro-gated). |
| custom + animated emojis | **Done** | `crates/ui/src/emoji.rs`, `crates/ui/src/avatars.rs`; FakeNitro for unboosted servers. |
| stickers and GIFs | **Done** | `crates/ui/src/stickers.rs`, `crates/ui/src/emoji_picker.rs`, `crates/client-core/src/gifs.rs`. |
| pinning | **Done** | Pin/unpin actions plus a pinned-messages popout in `crates/ui/src/search.rs`; wire types in `crates/discord-protocol/src/pins.rs`. |
| bookmarks and reminders | **Missing** | No bookmark store/UI and no reminder scheduling; no `bookmark` key in the Fluent catalogs. |
| message links | **Done** | `crates/ui/src/markdown.rs` link parsing, copy-link actions, Discord link routing. |
| drafts | **Done** | Drafts table in `crates/local-store/src/lib.rs`, restore in `apps/desktop/src/main.rs`, `crates/ui/src/reading.rs`. |
| typing indicators | **Done** | `crates/client-core/src/typing.rs`, `crates/ui/src/typing.rs`. Typing dots in the channel list are 1.4.0 work. |
| read/unread indicators | **Done** | `crates/client-core/src/read_state.rs`, `crates/ui/src/notifications.rs`, `crates/ui/src/categories.rs`. |
| mark as unread | **Done** | `crates/ui/src/timeline.rs` (`mark_unread`), `State::prepare_mark_unread`. |
| jump to original message | **Done** | Reply jump/`TargetReveal` in `crates/ui/src/timeline.rs`, search-result jump in `crates/ui/src/search.rs`. |
| timestamps | **Done** | `crates/ui/src/markdown.rs` timestamp rendering; timezone display is 1.4.0 work. |
| edited indicators | **Done** | `EditMarker` in `crates/ui/src/markdown.rs`, edit timestamp from the model. |
| markdown | **Partial (1.4.0)** | `crates/ui/src/markdown.rs` covers the CommonMark subset (bold/italic/code/spoilers/quotes/lists). Tables are the 1.4.0 gap. |
| code blocks with syntax highlighting | **Done** | `crates/ui/src/highlight.rs` (hand-written tokenizer with per-language tables) rendered by `markdown.rs`. |
| spoilers | **Done** | `crates/ui/src/markdown.rs` bounded spoiler regions and media reveal. |
| TTS messages | **Missing** | No `/tts` composer action and every send payload hard-codes `"tts": false` (`crates/discord-api/src/lib.rs`). Permission text exists in `channel_permissions.rs` only. |
| silent messages | **Done** | `crates/ui/src/silent_message.rs`, `SUPPRESS_NOTIFICATIONS` handling in `timeline.rs`; SilentMessageToggle plugin. |
| polls | **Done** | `crates/ui/src/polls.rs`, `crates/client-core/src/polls.rs`, `crates/model/src/polls.rs`. |
| voice messages | **Done** | `apps/desktop/src/recorder.rs`, `crates/ui/src/waveform.rs`, `crates/discord-api/src/upload.rs`; unofficial `IS_VOICE_MESSAGE` flag, live send unverified. |
| file attachments | **Done** | `crates/ui/src/attachments.rs`, `apps/desktop/src/uploads.rs`. |
| drag-and-drop uploads | **Done** | `ctx.input.raw.dropped_files` handling in `crates/ui/src/lib.rs`, `apps/desktop/src/main.rs`, `apps/desktop/src/uploads.rs`. |
| image/video previews | **Done** | `crates/ui/src/attachments.rs`, `crates/ui/src/embeds.rs`, `apps/desktop/src/video/`. |
| audio playback | **Done** | `apps/desktop/src/audio.rs`, `crates/ui/src/audio.rs`. |
| link previews/embeds | **Done** | Discord-provided embeds render in `crates/ui/src/embeds.rs`; external pages are not fetched for previews by design. |
| message search | **Done** | `crates/ui/src/search.rs`, `crates/client-core/src/search.rs`, `crates/model/src/search.rs`. |
| history pagination | **Done** | Back-pagination in `crates/client-core/src/lib.rs`, `crates/session-cache`. |
| infinite scrolling | **Done** | `crates/ui/src/timeline.rs` viewport + `crates/ui/src/scroll.rs`. |
| slash commands | **Done** | `crates/ui/src/slash_commands.rs`, `crates/client-core/src/application_commands.rs`. |
| username/role/channel autocomplete | **Done** | `crates/ui/src/mentions.rs` (users, roles, channels, timestamps, games). |
| emoji autocomplete | **Done** | `crates/ui/src/mentions.rs`, `crates/ui/src/emoji_picker.rs`. |
| message context menus | **Done** | `crates/ui/src/text_menu.rs`, `crates/ui/src/timeline.rs`, `crates/ui/src/post_menu.rs`-equivalent code. |
| failed message retry | **Partial** | Rejected rows show reason and dismiss actions (`crates/ui/src/pending.rs`), and failed edits keep text, but there is no one-click resend of the same nonce. |
| upload progress and cancellation | **Done** | `apps/desktop/src/uploads.rs` progress/cancel channels, `crates/ui/src/pending.rs` upload strip. |

### 2.3 DMs and friends

| Item | Status | Evidence / gap |
| --- | --- | --- |
| private DMs | **Done** | `crates/ui/src/user_direct.rs`, `crates/ui/src/categories.rs`. |
| group DMs | **Done** | `crates/ui/src/group_menu.rs`, `crates/client-core/src/group_actions.rs`. |
| group names/icons | **Done** | `crates/ui/src/group_menu.rs`, `apps/desktop/src/group_icon.rs`. |
| friends list | **Done** | `crates/ui/src/friends.rs` (Online / All / Pending / Blocked). |
| online friends | **Done** | `friends.rs` Online tab using bounded presence scans. |
| incoming/outgoing requests | **Done** | `crates/ui/src/friends.rs` request page; `crates/ui/src/pending.rs`. |
| mutual friends | **Done** | Profile request with `with_mutuals` in `crates/client-core/src/profile.rs`, rendered in `crates/ui/src/profiles.rs`. |
| mutual servers | **Done** | Same profile response, rendered as mutual guilds. |
| friend nicknames | **Done** | `crates/ui/src/contact_editor.rs` nickname editor. |
| user notes | **Done** | `crates/ui/src/contact_editor.rs`, private note read/write in `crates/client-core/src/profile.rs`. |
| block/unblock | **Done** | `crates/client-core/src/user_actions.rs`. |
| ignore users | **Done** | Local ignore in `crates/client-core/src/user_actions.rs`; hidden-message tweak in `crates/ui/src/reading.rs`. |
| message requests | **Done** | `crates/ui/src/categories.rs` Message Requests section, accept/ignore bar in `crates/ui/src/lib.rs`. |
| spam inbox | **Partial** | Spam flags are tracked (`user_actions.rs` `spam_directs`/`spam_requests`) but there is no Spam inbox view; only the Spam Filter setting exists. |
| close/reopen DMs | **Done** | `State::close_dm` in `crates/client-core/src/user_actions.rs`; DMs reopen on a new message. |
| DM notifications | **Done** | `apps/desktop/src/notification_runtime.rs`, `crates/ui/src/notification_settings.rs`; message peek in DMs is 1.4.0 work. |
| private voice/video calls | **Done** | `crates/client-core/src/voice.rs`, `crates/ui/src/voice.rs`, `crates/discord-voice/`. |
| group calls | **Done** | Same call engine with group-DM recipients. |
| add/remove group members | **Partial** | Adding recipients works (`group_actions.rs`); removing a member has no action. |
| group ownership management | **Missing** | No transfer-ownership or owner-remove-member flow; only rename/icon/leave/add. |

### 2.4 Servers and navigation

| Item | Status | Evidence / gap |
| --- | --- | --- |
| create/join/leave servers | **Done** | `crates/client-core/src/guild_creation.rs`, `crates/ui/src/join_server.rs`, `crates/ui/src/server_menu.rs`. |
| server discovery | **Missing** | No discovery browsing; `crates/ui/src/server_admin.rs` only labels a server's join method. |
| templates | **Missing** | No guild-template browse/apply flow. |
| folders | **Done** | `crates/ui/src/guild_folders.rs`, `crates/client-core/src/guild_folders.rs`. |
| drag-and-drop ordering | **Done** | Folder/server/channel reordering in `guild_folders.rs` and `crates/ui/src/categories.rs`. |
| icons/banners | **Done** | Server settings profile page (`crates/ui/src/server_settings.rs`) uploads icon and banner. |
| animated icons | **Done** | Animated avatar/icon path in `crates/ui/src/avatars.rs`. |
| server profiles | **Done** | `server_settings.rs` profile form (name, description, traits, banner, icon). |
| server tags | **Partial** | Clan tags are displayed on profiles/members (`crates/model/src/profile.rs`, `crates/ui/src/profiles.rs`) but the account cannot choose/edit its tag. |
| invite links | **Done** | `crates/ui/src/server_invites.rs`, `crates/ui/src/invites.rs`. |
| vanity invites | **Missing** | No vanity URL read/rotate; only a join-method label in `server_admin.rs`. |
| member lists | **Done** | `crates/ui/src/categories.rs`, member pane in `crates/ui/src/lib.rs`. |
| server search | **Done** | Search is guild-scoped in `crates/ui/src/search.rs` (whole server, `in:` narrows). |
| server home/guide | **Partial** | Empty channels show a welcome header (`crates/ui/src/timeline.rs` `channel_welcome`); no server Home/Guide tab. |
| onboarding | **Done** | Member onboarding/rules flow in `crates/ui/src/onboarding.rs`, `crates/client-core/src/onboarding.rs`. |
| boosts | **Partial** | Boost system messages render (`crates/ui/src/timeline.rs`); no boost status/management UI. |
| announcements | **Partial** | Announcement channels are browsable/postable as text (`crates/ui/src/categories.rs` kind 5); no crosspost/publish action. |
| insights | **Missing** | No server insights page or API. |
| quick switcher | **Done** | `crates/ui/src/switcher.rs` (Ctrl/Cmd+K style). |
| channel browsing | **Done** | `crates/ui/src/channel_browser.rs`. |
| favorite channels | **Done** | Favorites shortcut roster in `crates/ui/src/shortcuts.rs`. |
| hide muted channels | **Done** | `HideMuted` action in `crates/client-core/src/channel_actions.rs`, `crates/ui/src/channel_menu.rs`. |
| unread server badges | **Done** | `crates/ui/src/notifications.rs` rail badges. |
| server notification settings | **Done** | `crates/ui/src/server_notifications.rs`, `crates/client-core/src/server_actions.rs`. |

Note: "hide servers" is 1.4.0 work and is not a separate checklist item.

### 2.5 Channel types

| Item | Status | Evidence / gap |
| --- | --- | --- |
| text | **Done** | `crates/ui/src/categories.rs` kind 0, `crates/ui/src/timeline.rs`. |
| voice | **Done** | kinds 2 and 13 share the voice lane; stage behaviour itself is missing. |
| categories | **Done** | kind 4, collapsible and reorderable in `categories.rs`. |
| announcement | **Partial** | kind 5 is listed and usable as text; no publish/follow tools. |
| public threads | **Done** | `crates/ui/src/thread_create.rs`, `crates/client-core/src/threads.rs`, `crates/ui/src/archives.rs`. |
| private threads | **Partial** | Private archived threads load (`crates/discord-api/src/archives.rs` kind 12); creation only offers normal threads. |
| forum | **Done** | `crates/ui/src/forum.rs`, `crates/client-core/src/forum.rs`. |
| media | **Done** | kind 16 handled as a forum-family channel (`categories.rs`, `forum.rs`). |
| stage | **Missing** | Explicitly labelled "Stage channel · not implemented" in `crates/ui/src/categories.rs`; no speaker/audience logic. |
| rules | **Done** | Rules text channels and rule screening are handled by `crates/ui/src/onboarding.rs`. |
| AFK | **Done** | AFK channel and timeout fields in `crates/ui/src/server_settings.rs`. |
| channel permissions | **Done** | `crates/ui/src/channel_permissions.rs`, `crates/model/src/permissions.rs`. |
| topics | **Done** | Channel topic in settings and hidden-channel preview (`channel_menu.rs`, `server_settings.rs`). |
| slowmode | **Done** | `crates/client-core/src/slowmode.rs`, channel settings. |
| age restriction | **Done** | NSFW switch in channel settings (`channel_menu.rs`). |
| channel cloning | **Missing** | No clone action or `/channels/{id}/clone` call. |
| archived threads | **Done** | `crates/client-core/src/archives.rs`, `crates/discord-api/src/archives.rs`, `crates/ui/src/archives.rs`. |
| forum tags | **Done** | `crates/ui/src/forum_settings.rs`, `crates/model/src/forum.rs`. |
| sorting | **Done** | `forum_settings.rs` (activity/creation) and search sort in `search.rs`. |
| layouts | **Done** | `forum_settings.rs` list/gallery, applied in `crates/ui/src/forum.rs`. |
| channel following | **Done** | Follow/unfollow in `crates/ui/src/channel_menu.rs`, `crates/client-core/src/channel_actions.rs`. |
| text chat in voice channels | **Missing** | No text-in-voice channel surface; voice channels have no message timeline. |

### 2.6 Voice chat

| Item | Status | Evidence / gap |
| --- | --- | --- |
| join/disconnect | **Done** | `crates/client-core/src/voice.rs`, `crates/ui/src/voice.rs`, `apps/desktop/src/voice.rs`. |
| mute/deafen | **Done** | Same files; local mute/deafen state. |
| server mute/deafen | **Done** | Guild member moderation via `crates/discord-api/src/server_admin.rs`; UI in `crates/ui/src/voice.rs`. |
| per-user volume | **Done** | 64 slots in `crates/ui/src/voice.rs`, mixer in `crates/discord-voice/src/mixer.rs`. |
| input/output device selection | **Done** | `crates/ui/src/voice.rs` device popout and Settings › Voice. |
| automatic device switching | **Done** | `crates/discord-voice/src/audio.rs` reopens devices when the system default changes. |
| push to talk | **Done** | Keybind action + focused/unfocused handling; `apps/desktop/src/platform` hotkeys. |
| push to mute | **Done** | `KeybindAction::PushToMute` in `crates/model/src/keybinds.rs`. |
| voice activity detection | **Done** | Open-mic threshold (`sensitivity_db`) in `crates/model/src/voice_settings.rs`. |
| input sensitivity | **Done** | Same threshold plus input-level meter in `crates/ui/src/voice.rs`. |
| noise suppression | **Done** | WebRTC / RNNoise / DeepFilterNet / Auto in `crates/model/src/voice_settings.rs`, `crates/discord-voice/src/audio.rs`, `crates/deepfilternet`. |
| echo cancellation | **Done** | `crates/discord-voice/src/audio/echo.rs` (Sonora AEC3). |
| automatic gain control | **Done** | `Processing::automatic_gain` in `voice_settings.rs`. |
| noise reduction | **Done** | DeepFilterNet path, with load-based Auto fallback. |
| mic test | **Done** | Microphone preview/input-level controls in `crates/ui/src/voice.rs`. |
| voice filters | **Partial (1.4.0)** | No pitch/filter chain in `crates/discord-voice/src/audio.rs` yet; voice changer is 1.4.0 work. |
| connection statistics | **Partial** | Ping only (`crates/ui/src/voice_latency.rs`); no bitrate/loss/jitter summary in the call UI. |
| packet loss/latency monitoring | **Partial** | RTT is sampled and displayed; packet loss/jitter exist in diagnostics (`crates/discord-voice/src/diagnostics.rs`) but are not user-facing. |
| automatic reconnection | **Done** | Bounded rejoin budget in `crates/client-core/src/voice.rs`; explicit voice rejoin improvements are 1.4.0 work. |
| voice region selection | **Missing** | No region picker or `rtc_region` write in `crates/discord-voice` or voice UI. |
| bitrate | **Partial** | Microphone quality (channel bitrate vs 510 kb/s max) in `voice_settings.rs`; no per-channel bitrate editor. |
| speaking indicators | **Done** | Gateway op 5 send/receive in `crates/discord-voice/src/transport.rs`, `Status::Speaking`, UI ring in `crates/ui/src/voice.rs`. |
| voice channel statuses | **Missing** | No `voice-status` text route or UI. |
| member limits | **Partial** | Client enforces the 64-participant safety cap (`MAX_PARTICIPANTS`); channel `user_limit` is modelled but join enforcement is Discord's. |
| soundboard | **Missing** | No sound playback or soundboard picker. |
| custom soundboard uploads | **Missing** | No soundboard management. |
| entrance sounds | **Missing** | Only local UI cues (`UserJoin` in `notification_preferences.rs`); no server entrance sound. |
| stage speakers/audience | **Missing** | Stage channels are not implemented. |
| request to speak | **Missing** | No hand-raise/speaker request flow. |
| E2EE audio (DAVE) | **Done** | DAVE/MLS state machine in `crates/discord-voice/src/{crypto,transport,test_mls}.rs`; required before media. |

### 2.7 Video and screen share

| Item | Status | Evidence / gap |
| --- | --- | --- |
| webcam | **Done** | `crates/discord-voice/src/camera.rs`, `apps/desktop/src/video/`, `crates/ui/src/video.rs`. |
| camera selection | **Done** | Camera device picker in `crates/ui/src/voice.rs`. |
| camera preview | **Done** | Local preview texture in `crates/ui/src/voice.rs`, `apps/desktop/src/video/output.rs`. |
| virtual backgrounds | **Missing** | No segmentation/background path. |
| background blur | **Missing** | Same; no video effect stage. |
| screen sharing | **Done** | `crates/discord-voice/src/screen/`, `crates/ui/src/screen.rs`. |
| window sharing | **Done** | Window source enumeration in `crates/discord-voice/src/screen/capture_windows.rs` and macOS/Linux pickers. |
| application audio capture | **Partial** | `screen/audio_windows.rs`, `screen/audio_linux.rs`; no macOS application-audio capture. |
| stream quality | **Done** | Resolution/FPS model in `crates/client-core/src/screen.rs`, UI in `crates/ui/src/screen.rs`. |
| resolution/FPS selection | **Done** | `crates/ui/src/screen.rs` presets and offered rates. |
| hardware encode/decode | **Done** | `crates/discord-voice/src/video_encode_windows.rs`, `video_encode_macos.rs`, `video_receive.rs` hardware decoder with software fallback. |
| multiple simultaneous streams | **Partial** | Up to two watches are retained (`crates/client-core/src/voice.rs` test `two_watches_are_bounded`), but the stage focuses one at a time. |
| stream previews | **Done** | Hover preview/Watch button in `crates/ui/src/voice.rs`; BiggerStreamPreview tweak. |
| fullscreen | **Done** | `voice_fullscreen` in `crates/ui/src/lib.rs`, stage focus in `voice.rs`. |
| picture-in-picture | **Missing** | No PIP viewport/window. |
| stream volume | **Done** | `voice_stream_volume` in `crates/ui/src/voice.rs`, mixer gain in `crates/discord-voice/src/transport.rs`. |
| grid/focus layouts | **Partial** | Tiles auto-arrange (`voice.rs` stage tiles); no grid/focus selector. |
| pop-out video windows | **Missing** | No second viewport/window for a stream. |
| stream notifications | **Done** | Stream-live notices and badges in `crates/ui/src/voice.rs`, `crates/client-core/src/voice.rs`. |
| clips | **Missing** | No clip capture/upload path. |
| E2EE video | **Done** | DAVE video encryption in `crates/discord-voice/src/transport.rs` (camera and screen access units). |

### 2.8 Profiles

| Item | Status | Evidence / gap |
| --- | --- | --- |
| avatars incl. animated | **Done** | `crates/ui/src/avatars.rs`, `apps/desktop/src/avatars.rs`. |
| banners | **Done** | Profile banner rendering in `crates/ui/src/profiles.rs`; server banner editing in `server_settings.rs`. |
| display names/usernames | **Done** | `crates/model/src/profile.rs`, `crates/ui/src/profiles.rs`. |
| About Me | **Done** | Bio in profile card and editor (`crates/ui/src/profile_edit.rs`). |
| pronouns | **Done** | `profile_edit.rs`, profile card. |
| profile themes | **Done** | `theme_colors` in `crates/model/src/profile.rs`, `shown_theme_colors` in `crates/ui/src/profiles.rs`. |
| accent colors | **Done** | Profile accent edit/display (`profile_edit.rs`, `profiles.rs`). |
| badges | **Done** | Badge catalog and display in `crates/ui/src/badges.rs`, `crates/discord-api/src/badges.rs`. |
| avatar decorations | **Done** | `crates/ui/src/avatars/cosmetics.rs`. |
| profile effects | **Done** | `avatars/cosmetics.rs` effect layers. |
| nameplates | **Done** | `avatars/cosmetics.rs` nameplate path. |
| server tags | **Partial** | Displayed (`clan` in `model/profile.rs`, `profiles.rs`); no editing. |
| per-server avatars | **Done** | `ServerDraft` avatar in `crates/ui/src/profile_edit.rs`. |
| per-server nicknames | **Done** | `profile_edit.rs`, server member menu in `server_admin.rs`. |
| per-server bio/banner | **Partial** | Per-server bio and pronouns exist in `ServerProfileEdit`; no per-server banner. |
| account creation date | **Done** | Snowflake-derived date in profile card (`profiles.rs`). |
| server join date | **Done** | Member `joined_at` rendered in `profiles.rs` / `server_admin.rs`. |
| mutual friends/servers | **Done** | `with_mutuals` in `client-core/src/profile.rs`, rendered in `profiles.rs`. |
| connected accounts | **Done** | `ProfileConnection` in `model/profile.rs`, rendered in `profiles.rs`. |
| mini popouts | **Done** | Compact card in `crates/ui/src/profiles.rs`. |
| full profile windows | **Done** | Full profile modal in `profiles.rs`. |
| profile privacy controls | **Partial** | Per-server DM/request/activity privacy in `crates/ui/src/server_privacy.rs`; no global profile-visibility control. |

### 2.9 Presence and activities

| Item | Status | Evidence / gap |
| --- | --- | --- |
| online/idle/DND/invisible | **Done** | `PresenceStatus` in `crates/model/src/lib.rs`, account menu in `crates/ui/src/account_menu.rs`. |
| custom status + emoji | **Done** | `crates/ui/src/account_menu.rs`. |
| status expiration | **Done** | `expires_at_ms`/`ClearAfter` in `account_menu.rs`. |
| game detection | **Done** | `apps/desktop/src/game_activity.rs`, `crates/platform/src/processes.rs`. |
| registered games | **Done** | `crates/ui/src/registered_games.rs`, `crates/model/src/registered_games.rs`. |
| rich presence | **Done** | `crates/ui/src/rich_presence.rs`, custom RPC extension. |
| app activity | **Done** | Activity objects in `model`/`protocol`, rendered by `rich_presence.rs`. |
| Spotify status | **Done** | `apps/desktop/src/spotify.rs`, `crates/discord-api/src/spotify.rs`, `crates/ui/src/spotify_island.rs`. |
| Spotify Listen Along | **Missing** | No join-session/listen-along call. |
| Xbox/PlayStation activity | **Partial** | Remote console presence renders as a generic activity; no console-specific UI or linking. |
| game invites | **Missing** | No invite/join-request activity action. |
| join game buttons | **Missing** | No Join button for another user's game activity. |
| recent activity | **Partial** | Profile activity boards load (`crates/ui/src/profiles.rs`); no Recent Activity history. |
| activity sharing controls | **Done** | `crates/ui/src/settings.rs` Activity page, `apps/desktop/src/game_activity.rs`. |
| mobile/desktop indicators | **Done** | `crates/ui/src/platform_indicators.rs`, PlatformIndicators plugin. |
| automatic idle | **Done** | `crates/platform/src/idle.rs` feeds presence/away handling. |

### 2.10 Server administration

| Item | Status | Evidence / gap |
| --- | --- | --- |
| name/description/branding | **Done** | `crates/ui/src/server_settings.rs` profile form. |
| ownership transfer | **Missing** | No transfer action or owner-change request. |
| deletion | **Done** | Delete confirmation in `server_settings.rs`, API in `crates/discord-api/src/server_settings.rs`. |
| roles CRUD | **Done** | `crates/ui/src/server_roles.rs`, `crates/discord-api/src/server_roles.rs`. |
| role hierarchy | **Done** | Role ordering and hierarchy checks in `server_roles.rs`, `crates/client-core/src/permissions.rs`. |
| role colors/icons | **Done** | Role color and icon editing in `server_roles.rs`. |
| permission editor | **Done** | Role permissions and channel overwrites (`server_roles.rs`, `channel_permissions.rs`). |
| administrator permission | **Done** | Administrator bit modelled and shown in the permission editor. |
| channel overrides | **Done** | `crates/ui/src/channel_permissions.rs`, channel settings dialog. |
| category sync | **Done** | Category/channel overwrite editing shares the same draft and synced visibility switch. |
| member management | **Done** | `crates/ui/src/server_admin.rs` members page. |
| nicknames | **Done** | Member menu and `SetNickname` action. |
| assign/remove roles | **Done** | Member role menu in `server_admin.rs`. |
| kicks/bans | **Done** | `crates/ui/src/moderation.rs`, `discord-api/src/server_admin.rs`. |
| timeouts | **Done** | `moderation.rs` timeout durations and edit path. |
| ban list/unban | **Missing** | No `GET /guilds/{guild}/bans` page and no unban action (`DELETE` on a ban is absent). |
| prune | **Done** | Prune dialog and API in `server_admin.rs` / `discord-api/src/server_admin.rs`. |
| audit log | **Done** | `crates/ui/src/server_audit_log.rs`, `crates/client-core/src/server_audit_log.rs`. |
| invite management | **Done** | `crates/ui/src/server_invites.rs`. |
| webhooks | **Done** | `crates/ui/src/server_integrations.rs` (single bounded webhook draft). |
| emoji management | **Done** | Emoji table/upload/delete in `crates/ui/src/server_admin.rs`. |
| sticker management | **Done** | `crates/ui/src/server_stickers.rs`. |
| soundboard management | **Missing** | No soundboard CRUD. |
| bot management | **Missing** | No bot/application management page. |
| integrations | **Done** | `server_integrations.rs` integration cards. |
| linked roles | **Missing** | No linked-role metadata/connection UI. |
| verification levels | **Done** | `crates/ui/src/server_settings.rs` safety page. |
| default notifications | **Done** | Engagement page default notification level. |
| system messages | **Done** | Engagement page system message channel/events. |
| AFK config | **Done** | AFK channel + timeout in `server_settings.rs`. |
| safety alerts | **Missing** | No AutoMod alert/quarantine settings. |

### 2.11 Community and moderation

| Item | Status | Evidence / gap |
| --- | --- | --- |
| community config | **Missing** | No community enable/disable or community settings page. |
| AutoMod | **Missing** | Only blocked-send text (`AUTOMOD_BLOCKED` in `client-core/src/lib.rs`) and audit-log labels; no rule configuration. |
| keyword filters | **Missing** | No AutoMod keyword rules. |
| spam filters | **Missing** | No AutoMod spam rules. |
| mention limits | **Missing** | No AutoMod mention-limit rule. |
| blocked words | **Missing** | No blocked-word list. |
| AutoMod exemptions | **Missing** | No exemption editor. |
| raid protection | **Missing** | No raid-protection controls. |
| rules screening | **Done** | Member rules screen in `crates/ui/src/onboarding.rs`, `crates/client-core/src/onboarding.rs`. |
| member applications | **Missing** | No join-application review page. |
| onboarding questions | **Done** | `onboarding.rs` prompts/answers. |
| self-assign roles/channels | **Missing** | No self-role/channel picker. |
| welcome pages | **Missing** | No server welcome-screen editor; only per-channel welcome text. |
| server resources | **Missing** | No resources tab. |
| scheduled events | **Missing** | No guild events model/API/UI (only audit-log labels). |
| event invites | **Missing** | No event invite flow. |
| event reminders | **Missing** | No reminder scheduling. |
| pause invites | **Done** | `crates/ui/src/server_invites.rs`, `crates/client-core/src/server_admin.rs`. |
| security actions | **Missing** | No raid/security action controls. |
| insights | **Missing** | No insights page. |
| announcement publishing | **Missing** | No crosspost/publish action. |
| linked announcement channels | **Missing** | No following/listing of announcement channels beyond normal channel following. |
| server subscriptions | **Skip** | Paid server subscriptions; billing/entitlement surface, out of scope. |
| server shops | **Skip** | Paid shop; money and entitlements, out of scope. |

### 2.12 Search

| Item | Status | Evidence / gap |
| --- | --- | --- |
| global quick search | **Partial** | Search is scoped to the selected server or DM (`crates/ui/src/search.rs`, `client-core/src/search.rs`); no all-servers/all-DMs query mode. |
| server search | **Done** | Guild-scoped query with `in:` narrowing. |
| DM search | **Done** | Conversation search uses the same pane. |
| by user | **Done** | `from:` filter (`crates/ui/src/search_filters.rs`). |
| by channel | **Done** | `in:` filter. |
| by date range | **Done** | `before:`/`after:` with date picker (`search_date_picker.rs`). |
| by mentions | **Done** | `mentions:` filter. |
| by attachment type | **Done** | `has:image/video/file/sound/...` (`crates/model/src/search.rs`). |
| by links | **Done** | `has:link`. |
| by pinned | **Done** | `pinned:true/false`, pinned popout. |
| exact phrases | **Done** | Quoted content is sent to Discord as content; Discord evaluates it. |
| result previews | **Done** | Bounded excerpts and attachments in `crates/model/src/search.rs`, `crates/ui/src/search.rs`. |
| sorting | **Done** | Newest/oldest (`search_oldest`), applied by the service. |
| jump to result | **Done** | Result opens and reveals the message (`timeline.rs` reveal). |
| member search | **Done** | `crates/client-core/src/member_search.rs`, `crates/ui/src/member_search.rs`. |
| emoji search | **Done** | `crates/ui/src/emoji_picker.rs`. |
| GIF search | **Done** | `crates/client-core/src/gifs.rs`, `emoji_picker.rs`. |
| sticker search | **Done** | `crates/ui/src/stickers.rs`. |
| settings search | **Partial** | Page-level keyword search only (`crates/ui/src/settings.rs` `Page::matches`); no per-control filtering/highlighting. |

### 2.13 Notifications

| Item | Status | Evidence / gap |
| --- | --- | --- |
| desktop notifications | **Done** | `crates/platform/src/notifications.rs`, `apps/desktop/src/notification_runtime.rs`. |
| sounds | **Done** | `apps/desktop/src/notification_sounds.rs`, `crates/model/src/notification_preferences.rs`. |
| unread badges | **Done** | `crates/ui/src/notifications.rs`, `crates/platform/src/badge.rs`. |
| mention counters | **Done** | Rail/channel badges in `notifications.rs`, `categories.rs`. |
| notification inbox | **Missing** | No inbox/history panel; badges only. |
| mentions inbox | **Missing** | No mentions list; folder helpers only jump to unread mentions. |
| friend request notifications | **Partial** | Request count appears on Home; no native notification or sound for a new request. |
| call notifications | **Partial** | Ring sounds and call card (`notification_runtime.rs`, `voice.rs`); no OS notification for an incoming call. |
| event notifications | **Missing** | No scheduled events, so no event alerts. |
| activity notifications | **Missing** | No activity feed or activity alert. |
| per-server | **Done** | `crates/ui/src/server_notifications.rs`. |
| per-channel | **Done** | Channel notification levels in `channel_menu.rs` / `channel_actions.rs`. |
| mute servers/channels/DMs | **Done** | Server/channel/DM mute actions. |
| temporary mute durations | **Done** | 15 min–24 h in the channel mute submenu (`channel_menu.rs`); server mute is still boolean. |
| suppress @everyone/@here | **Done** | `suppress_everyone` in server notifications. |
| suppress role mentions | **Done** | `suppress_roles` in server notifications. |
| taskbar/dock badges | **Done** | `crates/platform/src/badge.rs`; Linux reports unavailable. |
| notification previews | **Partial (1.4.0)** | OS notifications carry title/body (`notification_runtime.rs`); no privacy toggle. Message peek in DMs is 1.4.0 work. |
| DND integration | **Missing** | Do Not Disturb is a presence state; no OS Focus/quiet-hours integration. |

### 2.14 Appearance

| Item | Status | Evidence / gap |
| --- | --- | --- |
| light/dark/midnight themes | **Done** | Variants and palettes in `crates/ui/src/design.rs`; Midnight-class preset is Nightfall. |
| premium themes | **Skip** | Nitro theme entitlement; out of scope. |
| system theme sync | **Done** | `crates/platform/src/system_theme.rs`, ThemePreference::System. |
| UI scaling | **Done** | Zoom percentage in `crates/model/src/reading_preferences.rs`, `crates/ui/src/reading.rs`. |
| chat font scaling | **Done** | Text sizes (chat/channels/members) in `reading_preferences.rs`, `settings.rs`. |
| message spacing | **Done** | Compact message spacing toggle in `crates/ui/src/reading.rs`. |
| compact mode | **Done** | `compact_messages` + IRC/compact rows in `timeline.rs`. |
| cozy mode | **Done** | Default row layout is cozy (`timeline.rs`). |
| saturation | **Missing** | No saturation/hue adjustment setting. |
| emoji animations | **Done** | Animated artwork gated by GIF/animation settings (`avatars.rs`). |
| reduced motion | **Partial** | Honours OS setting, `MELON_REDUCE_MOTION`, and the Animations plugin (`motion.rs`, `ui_fx.rs`); no in-app switch on an Accessibility page. |
| GIF autoplay | **Done** | `animate_gifs` in `reading_preferences.rs`. |
| animated avatar controls | **Done** | AlwaysAnimate plugin + GIF/animation toggles. |
| embedded media controls | **Done** | Play/pause/seek/volume in `crates/ui/src/audio.rs`, `video.rs`. |
| custom app icons | **Missing** | No user-selectable app/dock icon. |
| resizable sidebars | **Done** | Sidebar width and resizable panels (`reading.rs`, `lib.rs`). |
| member list toggle | **Done** | Show members in servers/DMs (`reading_preferences.rs`). |
| profile sidebar toggle | **Partial** | Docked DM profile panel exists (`profiles.rs`), but there is no setting to show/hide it. |

### 2.15 Accessibility

| Item | Status | Evidence / gap |
| --- | --- | --- |
| screen reader | **Partial** | AccessKit is compiled in and labels exist widely; no recorded VoiceOver/Narrator pass, no accessibility settings page. |
| keyboard-only navigation | **Partial** | Many focus/Tab paths and tests (`select.rs`, `categories.rs`, `timeline.rs`); not audited end to end. |
| high contrast | **Missing** | No high-contrast theme/flag. |
| reduced motion | **Partial** | Honours OS/env (`motion.rs`); no in-app control. |
| TTS controls | **Missing** | No TTS messages, so no TTS rate/voice controls. |
| accessible drag and drop | **Missing** | Folder/channel reordering is pointer-driven; no keyboard move commands. |
| visible focus | **Done** | Animated focus ring in `crates/ui/src/design.rs` / `motion.rs`. |
| color accessibility | **Done** | Palette and role-name contrast enforcement in `design.rs` (≥4.5:1 / ≥7:1 tests). |
| text size | **Done** | Three text-size sliders plus zoom. |
| accessible role colors | **Done** | Role colors lightened/darkened to meet contrast (`design.rs` `role_name_color`). |
| animation controls | **Done** | Animations plugin categories, speed, Reduce Motion. |
| notification sound controls | **Done** | Per-cue switches and volume (`notification_settings.rs`). |

### 2.16 Keyboard shortcuts

| Item | Status | Evidence / gap |
| --- | --- | --- |
| quick switcher | **Done** | `crates/ui/src/switcher.rs`, keybind action SwitchConversation. |
| switch servers | **Done** | Previous/NextServer in `crates/model/src/keybinds.rs`. |
| switch channels | **Done** | Previous/NextChannel. |
| jump between unreads | **Done** | Previous/NextUnreadChannel. |
| toggle mute | **Done** | ToggleMute. |
| toggle deafen | **Done** | ToggleDeafen. |
| push to talk | **Done** | PushToTalk, with global side-modifier polling. |
| open settings | **Missing** | No keybind action for opening Settings. |
| emoji picker | **Done** | OpenEmojiPicker. |
| GIF picker | **Done** | OpenGifPicker. |
| upload files | **Missing** | No attach-file shortcut action. |
| edit previous message | **Done** | EditLastMessage. |
| mark read | **Done** | MarkChannelRead. |
| answer/decline calls | **Missing** | No accept/decline keybind; call controls are pointer-driven. |
| fullscreen | **Partial** | Fullscreen stream is a UI control; no dedicated binding. |
| overlay | **Missing** | No game overlay. |
| custom global keybinds | **Partial** | Device-local keybinds plus OS-level PTT/push-to-mute polling (`crates/platform/src/hotkeys.rs`); not every action is bindable. |

### 2.17 Bots and applications

| Item | Status | Evidence / gap |
| --- | --- | --- |
| App Directory | **Missing** | No directory browse/install surface. |
| install apps | **Partial (1.4.0)** | Message/user context commands work (`user_menu.rs`, `timeline.rs`); "right-click bot Apps everywhere" (user-installed apps) is 1.4.0 work. |
| authorized apps | **Missing** | No `/oauth2/@me` list or revoke UI. |
| slash command execution | **Done** | `crates/ui/src/slash_commands.rs`, `crates/client-core/src/application_commands.rs`, `crates/discord-api/src/interactions.rs`. |
| command autocomplete | **Done** | `slash_commands.rs` picker and argument suggestions. |
| command permissions | **Partial** | Default member permissions and channel access are checked; per-command permission overrides are not loaded. |
| user context commands | **Done** | `crates/ui/src/user_menu.rs` (`application_commands_of(channel, 2)`). |
| message context commands | **Done** | `crates/ui/src/timeline.rs` (`application_commands_of(channel, 3)`). |
| buttons | **Done** | `crates/model/src/components.rs`, `crates/client-core/src/interactions.rs`. |
| select menus | **Done** | Generic component `options`/`values` handling in `components.rs` + interaction UI. |
| modals | **Done** | `Modal` in `crates/client-core/src/interactions.rs`, rendered by `crates/ui/src/timeline.rs`. |
| ephemeral messages | **Done** | Private replies bypass the persistent timeline (`interactions.rs`). |
| bot embeds | **Done** | `crates/ui/src/embeds.rs`. |
| rich components (v2) | **Done** | `components_v2` flag (`discord-protocol/src/lib.rs`) and media/gallery/container fields in `model/src/components.rs`. |
| application profiles | **Partial** | Bots use the normal user/profile card; no app-specific profile page (commands/permissions/links). |
| app permissions | **Partial** | Interaction permission bits are checked; installed-app permission management is absent. |
| Activities | **Missing** | No activity instance/launch flow (`ACTIVITY_*`/activity sessions unused by UI). |
| embedded games | **Missing** | No embedded activity webview/runtime. |
| app subscriptions | **Skip** | Paid app subscriptions; billing/entitlement surface. |

### 2.18 Nitro and premium

| Item | Status | Evidence / gap |
| --- | --- | --- |
| subscription management | **Skip** | Billing/subscription management. |
| premium emojis | **Partial** | FakeNitro keeps custom emoji usable and rewrites borrowed artwork (`crates/ui/src/fake_nitro.rs`); it is a workaround, not an entitlement. |
| cross-server emojis/stickers | **Done** | FakeNitro rewrite/fallback path. |
| larger uploads | **Skip** | Paid upload entitlement. |
| longer messages | **Skip** | Paid message-length entitlement. |
| higher-quality streaming | **Partial** | Screen share offers up to 2160p/60 without a Nitro gate; not an entitlement implementation. |
| animated profile customization | **Partial** | Local decorations/effects/nameplates and profile editing; no Nitro animated avatar/banner upload. |
| premium themes | **Skip** | Nitro theme entitlement. |
| server boosting | **Skip** | Paid boosts. |
| boost management | **Skip** | Paid boosts. |
| boost levels | **Skip** | Paid boosts. |
| gifting | **Skip** | Payments/gifting. |
| gift inventory | **Skip** | Payments/gifting. |
| gift redemption | **Skip** | Payments/gifting. |
| billing history | **Skip** | Billing. |
| payment methods | **Skip** | Billing. |
| cancellation | **Skip** | Billing/subscription management. |
| promotions | **Skip** | Payments/marketing. |

### 2.19 Shop and discovery

| Item | Status | Evidence / gap |
| --- | --- | --- |
| collectibles shop | **Skip** | Purchases; out of scope. |
| decoration/effect/nameplate previews | **Done** | Cosmetic catalog reads and renders in `crates/ui/src/avatars/cosmetics.rs`, `crates/discord-api/src/collectibles.rs`. |
| cosmetics inventory | **Partial** | Equipped cosmetics render and can be hidden locally; no owned-inventory browser. |
| cosmetic gifting | **Skip** | Payments/gifting. |
| Orbs | **Skip** | Automating Orbs gets accounts banned. |
| Quests (video, game) | **Skip** | Automating Quests gets accounts banned. |
| quest progress/rewards | **Skip** | Same. |
| server discovery | **Missing** | No discovery browse/join surface. |
| app discovery | **Missing** | No app directory. |
| LFG channels | **Missing** | No LFG channel type/flow. |

### 2.20 Privacy and security

| Item | Status | Evidence / gap |
| --- | --- | --- |
| friend request permissions | **Done** | `crates/ui/src/messaging_permissions.rs`, `server_privacy.rs`. |
| DM permissions | **Done** | Same; per-server DM allow/deny lists. |
| explicit media filter | **Partial (1.4.0)** | No blur/spoiler gate yet; BlurNSFW is 1.4.0 work. |
| spam protection | **Done** | Spam-filter setting in `messaging_permissions.rs`; Discord does the filtering. |
| blocked users | **Done** | `crates/client-core/src/user_actions.rs`, friends Blocked tab. |
| ignored users | **Done** | Local ignore plus hidden-message tweak. |
| report messages/users/servers | **Skip** | Reporting needs private endpoints/Discord's trust-and-safety flow; per instruction, do not build. |
| age verification interfaces | **Skip** | Requires identity/payment data and Discord's private flow. |
| Family Center | **Skip** | Parental-control backend is private and account-linked. |
| profile visibility | **Partial** | Per-server privacy lists; no global "who can see my profile/activity" control. |
| activity privacy | **Done** | Per-server activity privacy and account activity sharing. |
| data personalization | **Missing** | No personalization/privacy toggle beyond activity sharing. |
| data export | **Missing** | No local/account data export. |
| revoke authorized apps | **Missing** | No authorized-app list or revoke action. |
| voice encryption verification | **Partial** | DAVE is required before media (`discord-voice/src/transport.rs`), so calls are E2EE, but there is no verify-key/indicator UI. |
| revoke sessions | **Missing** | No session list/revoke. |
| security notifications | **Missing** | No new-login/security alert surface. |

### 2.21 Desktop integration

| Item | Status | Evidence / gap |
| --- | --- | --- |
| tray/menu bar | **Done** | `crates/platform/src/tray.rs` (+ macOS/Linux), `crates/platform/src/app_menu.rs`, `apps/desktop/src/tray_window.rs`. |
| minimize to tray | **Done** | Tray settings in `crates/ui/src/settings.rs`, startup/app settings. |
| launch on startup | **Done** | `crates/platform/src/startup.rs` (Windows/macOS; Linux reports unavailable). |
| background operation | **Done** | Window-close-to-tray and notification runtime. |
| native notifications | **Done** | `crates/platform/src/notifications.rs`. |
| native file picker | **Done** | `crates/platform/src/save.rs`, rfd usage in uploads/themes. |
| native context menus | **Partial** | All in-app menus are egui-drawn; OS-native menus are used only for the macOS app menu. |
| clipboard | **Done** | `egui` copy_text plus `apps/desktop/src/downloads.rs` media clipboard. |
| spell check | **Done** | `apps/desktop/src/spelling.rs`, `crates/ui/src/spelling.rs` (Hunspell). |
| deep links | **Partial** | Discord invite/user/channel links open in-app (`crates/ui/src/markdown.rs`, `apps/desktop/src/main.rs`); no OS protocol registration for `discord://`/`melon://`. |
| game overlay | **Missing** | No overlay process/window. |
| auto updates | **Done** | `apps/desktop/src/updater*.rs`. |
| hardware acceleration | **Done** | wgpu backends and GPU preference (`apps/desktop/src/gpu.rs`). |
| window state restore | **Done** | Window geometry in `apps/desktop/src/app_settings.rs`. |
| multiple windows | **Missing** | One eframe window; no second-window support. |
| proxy config | **Done** | Network page, `apps/desktop/src/proxy_auth.rs`, `crates/client-core/src/network_bypass.rs`. |
| connection troubleshooting | **Done** | Network page + gateway diagnostics + reconnect controls. |
| debug logs | **Done** | `crates/diagnostics/src/lib.rs`, Settings › Updates. |
| crash reporting | **Missing** | No panic hook or crash marker; a crash leaves only an opt-in diagnostics log. |
| language selection | **Done** | `crates/ui/src/i18n.rs` with 15 catalogs. |
| developer mode | **Missing** | No developer-mode toggle; diagnostics are env-gated. |
| copy message/channel/server/user IDs | **Done** | `crates/ui/src/{channel_menu,server_menu,user_menu}.rs`, message menu. |

### 2.22 Client extras

| Item | Status | Evidence / gap |
| --- | --- | --- |
| full plugin manager | **Done** | `crates/ui/src/extensions_ui.rs`, `apps/desktop/src/extensions.rs`. |
| custom plugin API | **Done** | Wasm host in `crates/extensions/`; `docs/extension-sdk-*.md`. |
| import Vencord themes | **Missing** | No CSS/DOM theme importer; themes are Melon token packages. |
| visual theme editor | **Done** | `crates/ui/src/theme_editor.rs`. |
| custom CSS where applicable | **Missing** | No CSS layer; egui palette tokens only. |
| native multi-account | **Partial** | Serial saved-account roster (`account_menu.rs`); one live session. |
| low RAM mode | **Partial (1.4.0)** | RAM budget/low-memory mode is 1.4.0 work; current caches are bounded (`session-cache`, `local-store`). |
| battery saver | **Partial** | GPU PowerSaving preference and steady-refresh offer; no battery-aware mode. |
| real-time CPU/RAM monitor | **Partial** | Performance overlay plugin shows FPS, UI build time, process memory and message-cache size (`crates/ui/src/performance.rs`); no CPU. |
| customizable sidebars | **Done** | Resizable column, sidebar width, favorites/folders. |
| tabbed conversations | **Missing** | No multi-conversation tabs. |
| split-screen channels | **Missing** | One conversation pane; search/voice panes are the only side surfaces. |
| multiple accounts in separate windows | **Missing** | One account and one window. |
| command palette | **Done** | Quick switcher (`crates/ui/src/switcher.rs`). |
| local bookmarks | **Missing** | No bookmark store. |
| custom notification sounds | **Partial** | Bundled cues with per-cue toggles (`apps/desktop/src/notification_sounds.rs`); no custom file import. |
| local profile customization | **Partial** | Profile edit + local cosmetic visibility; no local-only avatar/banner override. |
| custom animations | **Partial** | Animations plugin categories/speed; no user-authored animations. |
| transparent backgrounds | **Done** | Window effects and glass (`crates/ui/src/design.rs`, `crates/platform/src/window_effects/`). |
| workspace profiles | **Missing** | No named layout/theme presets per workspace. |
| emoji favorites | **Done** | FavoriteEmojiFirst + emoji picker favorites (`emoji_picker.rs`). |
| image zoom controls | **Done** | Attachment viewer wheel zoom/pan (`crates/ui/src/attachments.rs`). |
| plugin sandboxing | **Done** | `crates/extensions/src/runtime.rs` (wasmi, fuel/memory caps, capability consent). |
| settings import/export | **Missing** | Only theme packages export; no full settings backup. |
| plugin hot reload | **Missing** | No dev load/hot reload; extensions are installed packages. |
| local crash recovery | **Partial** | Corrupt-store quarantine (`local-store` `open_default_recovering`) exists; no crash marker/safe mode. |

---

## 3. Proposed releases

Sizes: **S** ≤ 1 week, **M** 1–3 weeks, **L** 4+ weeks. Order is value for a daily-driver
replacement, highest first. Workstreams are chosen so parallel agents touch different files.
Shared merge points (`crates/ui/src/lib.rs`, `crates/client-core/src/lib.rs`,
`crates/ui/locales/*/main.ftl`, `apps/desktop/src/main.rs`) should be serialised at the end of
each workstream, not owned by one agent throughout.

### 3.1 Melon 1.5 — daily-driver gaps (15 items)

| # | Item | Approach | Size | Files owned |
| ---: | --- | --- | --- | --- |
| 1 | Notification inbox (mentions + unreads) | New pane fed by existing unread/mention state; rows jump to the message. No new endpoint. | M | `crates/ui/src/inbox.rs` (new), `notifications.rs`, `crates/client-core/src/read_state.rs` |
| 2 | Inbox filters: mentions / unread / channel | Filter chips over the same inbox state; counts reuse `read_state`. | S | `inbox.rs` only |
| 3 | Local bookmarks + message reminders | SQLite table per account; reminder schedules a toast/notification and jumps to the message. | M | `crates/local-store/src/lib.rs`, new `crates/ui/src/bookmarks.rs`, `apps/desktop/src/notification_runtime.rs` |
| 4 | One-click retry for rejected sends | Keep the pending nonce/draft and re-dispatch the same payload from the rejected row. | S | `crates/ui/src/pending.rs`, `crates/client-core/src/lib.rs` |
| 5 | Custom notification sounds | Import a short WAV/OGG into local-store; play through the existing sound worker per cue. | S | `apps/desktop/src/notification_sounds.rs`, `crates/ui/src/notification_settings.rs` |
| 6 | Global search across servers and DMs | Fan out the existing `/search` route over joined guilds and DM channels with a bounded budget and merged, sorted pages. | M | `crates/client-core/src/search.rs`, `crates/ui/src/search.rs` |
| 7 | TTS messages | Add `/tts` composer action and send `tts: true` behind the Send TTS permission; optional local OS speech playback. | S | `crates/ui/src/timeline.rs`, `crates/discord-api/src/lib.rs`, `crates/client-core/src/message_actions.rs` |
| 8 | Ban list + unban | New server-settings page using `GET /guilds/{guild}/bans` and `DELETE /guilds/{guild}/bans/{user}`. | M | `crates/ui/src/server_admin.rs`, `crates/discord-api/src/server_admin.rs` |
| 9 | Vanity invite view/rotate | Read `GET /guilds/{guild}/vanity-url`, show it on the Invites page, rotate with confirmation. | S | `crates/ui/src/server_invites.rs`, `crates/discord-api/src/server_invites.rs` |
| 10 | Channel cloning | Clone action in the channel menu using `POST /channels/{id}/clone`, permission-gated. | S | `crates/ui/src/channel_menu.rs`, `crates/discord-api/src/channel_actions.rs` |
| 11 | Voice channel status + loss/jitter stats | `PUT /channels/{id}/voice-status` from the channel menu; surface transport loss/jitter in the call popup. | S/M | `crates/ui/src/voice.rs`, `crates/discord-voice/src/diagnostics.rs` |
| 12 | Picture-in-picture / pop-out stream | Second eframe viewport that draws the existing stream texture; same texture source, no new decode path. | M | `crates/ui/src/voice.rs`, `apps/desktop/src/main.rs` |
| 13 | Accessibility page | High-contrast palette, in-app Reduce Motion switch, focus/keyboard audit, text-size shortcuts. | M | new `crates/ui/src/accessibility.rs`, `settings.rs`, `design.rs` |
| 14 | Crash marker, safe mode, settings export | Panic hook writes a bounded marker; `--safe-mode` skips themes/extensions/GPU; JSON export without secrets. | M | `apps/desktop/src/main.rs`, `crates/local-store`, `settings.rs` |
| 15 | Developer mode | Toggle for IDs, gateway log, diagnostics and raw payload copy. | S | `crates/ui/src/settings.rs`, `crates/diagnostics/src/lib.rs` |

**Parallel split for 1.5**

- **Agent N (notifications/reading):** items 1–5. Owns `inbox.rs`, `bookmarks.rs`,
  `notifications.rs`, `pending.rs`, `notification_sounds.rs`, `local-store` migrations.
- **Agent S (search/send):** items 6–7. Owns `client-core/src/search.rs`, `ui/src/search.rs`,
  `message_actions.rs`, `discord-api/src/lib.rs` send payload.
- **Agent A (server admin):** items 8–10. Owns `server_admin.rs`, `server_invites.rs`,
  `channel_menu.rs` and the matching API files.
- **Agent V (voice/video):** items 11–12. Owns `ui/src/voice.rs`, `discord-voice/src/diagnostics.rs`
  and viewport wiring.
- **Agent P (platform/accessibility):** items 13–15. Owns `settings.rs`, new `accessibility.rs`,
  `design.rs`, `apps/desktop/src/main.rs`.

Merge order: N → S → A → V → P. `ui/lib.rs` enum/field additions and the 15 locale catalogs are
merged once per workstream by the integrator, not edited concurrently.

### 3.2 Melon 1.6 — community and server completeness (15 items)

| # | Item | Approach | Size | Files owned |
| ---: | --- | --- | --- | --- |
| 1 | Scheduled events + reminders | Guild events CRUD/list, event card in the channel header, local reminder before start. | M | new `crates/ui/src/events.rs`, `crates/discord-api/src/server_actions.rs`, gateway events |
| 2 | Stage channels | Join as audience, speaker/audience flags, request-to-speak, stage controls. | L | `crates/client-core/src/voice.rs`, `crates/ui/src/voice.rs`, `discord-voice/src/transport.rs` |
| 3 | Soundboard playback + uploads | List/play guild sounds; upload/delete with permission checks; route through the mixer. | M | `crates/ui/src/voice.rs`, `crates/discord-api` sound routes, `discord-voice/src/mixer.rs` |
| 4 | AutoMod configuration | Keyword/spam/mention rules, exemptions, actions; explicit "unsupported by Discord" fallbacks. | L | new `crates/ui/src/automod.rs`, `crates/discord-api/src/moderation.rs` |
| 5 | Community config, welcome screen, self-assign roles | Community settings page, welcome-screen editor, role/channel picker on join. | L | `server_settings.rs`, new `community.rs`, `onboarding.rs` |
| 6 | App Directory, installed apps, authorized apps | Directory browse/install, user-installed app list, `/oauth2/@me` read + revoke. | L | new `crates/ui/src/apps.rs`, `crates/discord-api/src/rpc.rs`/new apps module |
| 7 | Server discovery + templates | Discovery browse/join and template preview/apply. | M | new `discovery.rs`, `join_server.rs` |
| 8 | Announcement publishing + following | Crosspost action, followed-channel list, publish permission checks. | M | `channel_menu.rs`, `channel_actions.rs`, `server_integrations.rs` |
| 9 | Text chat in voice channels | Reuse the timeline for voice-channel text; join/leave independent of the call. | M | `categories.rs`, `client-core/src/channel_list.rs`, `timeline.rs` |
| 10 | Multi-stream grid/focus + per-stream volume | Layout selector and independent volume per watched stream (currently one volume). | M | `ui/src/voice.rs`, `client-core/src/voice.rs` |
| 11 | Group DM remove member + ownership transfer | Remove-recipient action and owner-only transfer, with hierarchy/confirmation. | S | `client-core/src/group_actions.rs`, `group_menu.rs` |
| 12 | Per-server banner + server tag selection | Extend `ServerProfileEdit` with banner; add clan-tag selection to profile edit. | S | `profile_edit.rs`, `crates/discord-api/src/profile_edit.rs` |
| 13 | Profile visibility + local data export | Global profile/activity visibility and a local data export (settings, drafts, bookmarks). | S | `server_privacy.rs`, new `privacy.rs`, `local-store` |
| 14 | Friend request / incoming call OS notifications | Route new relationship and ringing events through `notification_runtime`. | S | `notification_runtime.rs`, `client-core/src/notifications.rs` |
| 15 | Server insights | Read-only insights page; hide behind a capability probe because the route is private. | S/M | new `crates/ui/src/insights.rs`, `discord-api` |

### 3.3 Melon 1.7 — architecture and parity (15 items)

| # | Item | Approach | Size | Files owned |
| ---: | --- | --- | --- | --- |
| 1 | Tabbed conversations | Conversation tabs above the timeline, per-tab scroll/draft state; one gateway. | L | `ui/src/lib.rs`, new `tabs.rs`, `session-cache` |
| 2 | Multiple windows / concurrent accounts | Second `State`+`Connection` per window; shared credential/device worker. | L | `apps/desktop/src/main.rs`, `client-core`, `session-cache` |
| 3 | Plugin hot reload + dev console + dependencies | Dev-path load, invocation inspector, dependency metadata/resolution. | M | `crates/extensions/`, `extensions_ui.rs` |
| 4 | Vencord CSS-variable importer | Parse `:root` variables, map a fixed allowlist to palette tokens, report unsupported selectors. | M | `theme_editor.rs`, new `theme_import.rs` |
| 5 | Full accessibility pass | Screen-reader audit, accessible reorder commands, TTS controls, high-contrast QA. | M | `accessibility.rs`, `design.rs`, `categories.rs` |
| 6 | Virtual backgrounds / background blur | Camera frame effect stage before encode (segmentation or blur), platform GPU path. | M/L | `discord-voice/src/camera*`, `video_encode*` |
| 7 | Game invites/join + Spotify Listen Along | Activity join/invite actions and a Listen Along session join. | M | `rich_presence.rs`, `client-core/src/presence.rs`, `spotify.rs` |
| 8 | Activity parity: Xbox/PS, recent activity | Console-specific presence cards and a recent-activity list from profile boards. | M | `profiles.rs`, `rich_presence.rs` |
| 9 | Workspace profiles | Named layout/theme/density presets switchable per server. | M | `settings.rs`, `local-store`, `design.rs` |
| 10 | Offline cache browsing + local full-text search | Browse cached history per channel and query local-store FTS when offline. | M | `local-store`, `search.rs`, `cache.rs` |
| 11 | Voice polish: entrance sounds, request-to-speak UX, filter follow-up | Entrance cue and stage hand-raise polish; finish voice-filter presets. | M | `voice.rs`, `discord-voice/src/audio.rs` |
| 12 | Session management + authorized apps (read-only) | List/revoke sessions and authorized apps; no password changes. | L | new `security.rs`, `discord-api` |
| 13 | Leftovers: super reactions, tables, timezones, split messages | Finish the 1.4 partials and add burst-send where entitlement allows. | S | `reactions.rs`, `markdown.rs`, `composer_text.rs` |
| 14 | Inbox v2: grouping, rules, quiet hours | Group notifications, per-server rules, OS Focus/quiet-hours bridge. | M | `inbox.rs`, `notification_runtime.rs` |
| 15 | Performance CI: cold start, FPS, navigation | Instrument startup phases, frame percentiles and navigation latency; fail on regressions. | M | `apps/desktop/src/main.rs`, `ui/src/performance.rs`, `.github/workflows` |

---

## 4. Risks

### 4.1 Undocumented / unofficial Discord surfaces

These are already in the code and are **not** covered by Discord's public bot API. Treat every
one as "works until Discord changes it", and do not build a promise of support on it.

| Area | Route / mechanism | Code | Risk |
| --- | --- | --- | --- |
| Search | `/guilds/{guild}/messages/search`, `/channels/{channel}/messages/search` | `crates/discord-api/src/lib.rs`, `client-core/src/search.rs` | Normal-account route; paging caps and rate limits. Global search (1.5) multiplies request volume. |
| Member search | Guild member search | `client-core/src/member_search.rs`, `discord-gateway/src/member_search.rs` | Unofficial member listing; rate-limit sensitive. |
| Application commands | `/guilds/{guild}/application-command-index`, `/channels/{channel}/application-command-index`, `POST /interactions` | `client-core/src/application_commands.rs`, `discord-api/src/interactions.rs` | Index build gated; malformed commands have already broken catalogs (1.1.0 fix). User-installed apps (1.4) widen this. |
| Profiles / badges / cosmetics | `/users/{id}/profile`, `/users/{id}/badges`, `/collectibles-products/{sku}` | `client-core/src/profile.rs`, `discord-api/src/badges.rs`, `collectibles.rs` | Build-gated and experiment-gated; live delivery unverified. |
| GIF favorites | `/users/@me/settings-proto/2` | `discord-api/src/gif_favorites.rs` | Proto subtree replacement; unconfirmed writes. |
| Voice messages | `flags = 1 << 13` (`IS_VOICE_MESSAGE`) | `discord-api/src/upload.rs` | Unofficial flag; live send unverified (`docs/discord-compatibility.md`). |
| Normal-account voice | Gateway opcodes 13/4, voice op 5/15/23/31 | `discord-gateway/src/voice.rs`, `discord-voice/src/transport.rs` | DAVE/MLS and stream signalling are reverse-engineered; a change breaks calls. |
| QR login | remote-auth v2 | `discord-gateway/src/remote_auth.rs` | Already rejected with `20042` (KI-001). |
| Game mentions | `<@$APPLICATION_ID>` | `client-core/src/game_mentions.rs` | Unofficial; other clients may not render it. |
| Profile notes | Private note read/write | `client-core/src/profile.rs` | Private route, unverified. |

**New work that would add more unofficial surface:** scheduled events (bot-documented, normal
account unverified), AutoMod configuration (bot-documented), server insights (private),
ban list/unban (bot-documented), vanity URL (bot-documented), app directory/authorized apps
(private OAuth surfaces), Activities (private), and text-in-voice (new channel behaviour).
Each should ship behind a capability probe and a clear "Discord may refuse" state.

### 4.2 Account-flagging risk

Discord's Terms prohibit unofficial clients and automating a user account. The whole project
already carries that risk (README warning). These additions raise it further:

- **Anything that performs bulk or timed actions**: scheduled events/reminders are local (low),
  but AutoMod/raid configuration, mass invite creation, and bulk unban are server writes that can
  look automated.
- **App/activity automation**: installing or launching Activities and user-installed apps
  through a normal account is the highest-risk 1.6 area; keep it manual and one action at a time.
- **Voice/video non-standard paths**: DAVE, screen share and camera already rely on reverse
  engineering; adding stage/soundboard automation increases the chance of a voice ban.
- **Search fan-out**: global search across every guild is many requests in a short window. Cap
  concurrency and reuse the existing shared cooldown, or it will trip rate limits and flags.
- **Never build:** Orbs/Quests automation, Nitro/billing/gifting, account registration/deletion,
  Family Center, reporting flows, or anything that evades a restriction. These are already marked
  Skip above.

### 4.3 Delivery risks

- **Shared-file collisions.** `crates/ui/src/lib.rs`, `crates/client-core/src/lib.rs`,
  `crates/ui/locales/*/main.ftl` and `apps/desktop/src/main.rs` are touched by nearly every item.
  The workstream split in §3 is designed around that; an integrator must own the shared files.
- **i18n cost.** Every new UI string must land in all 15 catalogs in the same change
  (`AGENTS.md`). This is the main hidden cost in S-sized items.
- **Live verification is blocked by policy.** Most 1.5/1.6 items can be built and unit-tested
  offline, but cannot be claimed live-compatible without an owner-controlled session. Plan a
  manual verification pass per release rather than promising from code.
- **Performance regressions.** Notification inbox, global search and multi-window all add
  retained state. Keep them bounded and measure against §5; the hard requirement is <500 MB.

---

## 5. Performance targets vs. measurements

Sources: `PERFORMANCE_REPORT.md` (2026-12-06, Windows release build) and `docs/performance.md`
(macOS release demo builds, 2026-11-27 and 2026-11-30). Measurements are demo/synthetic where
noted; no live account, call or large guild was measured.

| Target | Measured | Status |
| --- | --- | --- |
| Idle RAM 80–150 MB | 127–128 MiB RSS with AccessKit off; 143–161 MiB with AccessKit on (macOS release demo, `docs/performance.md`). `PERFORMANCE_REPORT.md` has an older 45.2 MiB idle figure from a debug build with the login webview. | **Partial** — meets the band with accessibility off, exceeds 150 MiB with AccessKit on. |
| Messaging 150–300 MB | Not measured. No synthetic or live large-channel memory run exists. | **Missing (unmeasured)** |
| Voice 200–400 MB | Demo voice run: 142–158 MiB working set, 178–195 MiB private bytes (Windows, `docs/performance.md`). No real call with video/screen share. | **Partial (unmeasured under real media)** |
| Idle CPU < 1% | 0.03–1.45% (macOS, composer caret repaint), 0.26–0.65% (Windows voice demo). | **Partial** — often under 1%, not guaranteed. |
| Cold start < 2 s | Not measured. | **Missing (unmeasured)** |
| 60–120 FPS | Not measured; `FrameMetrics` exists behind env diagnostics/performance overlay. | **Missing (unmeasured)** |
| Local navigation < 50 ms | Not measured as UI latency. Replay reduces 100,000 events in ~82 ms (`docs/performance.md`), which is not the same metric. | **Missing (unmeasured)** |
| Distribution < 50 MB if feasible | Release executable 87.8–100.3 MB; macOS ZIP 61.5 MB; Windows payload ~100 MB. | **Not met** — code/data size dominates; only `panic=abort`/`opt-level=s` were considered and rejected (`PERFORMANCE_REPORT.md`). |
| Hard requirement: whole app < 500 MB | Peak measured ~161 MiB RSS (demo, AccessKit on) and ~195 MiB private bytes (voice demo). No messaging/video/48-hour soak measurement. | **Partial** — comfortably below in measured states; full-load proof is missing. |

Recommended early instrumentation (1.7 item 15 can move earlier if the owner wants a performance
gate): startup phase timestamps, frame-time percentiles in the performance overlay, navigation
latency around `State::select`, and a release-build messaging/voice memory soak.

---

## 6. Audit caveats

- Counts follow the checklist's own comma/semicolon items; some items bundle several behaviours
  (for example "scheduled events" and "event invites"), and they are marked Missing when the
  bundle has no code at all.
- "Done" is about code presence and UI wiring, not service acceptance. The repository's own
  docs are explicit that normal-account routes, voice and video are unverified live.
- 1.4.0 items are counted as Partial. The 1.4.0 list from the owner is mapped in the header; the
  items that are not separate checklist entries (hide servers, typing dots, voice rejoin, split
  messages, timezones) are noted next to their nearest item.
- No code was changed for this audit; the only file written is this document.
