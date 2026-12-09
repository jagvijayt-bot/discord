# Serein interface direction

Serein follows the familiar three-column messaging layout and density of a modern desktop chat
client, but it is not a visual clone: it uses its own cool blue-grey neutrals, the Serein azure
accent, softer corner radii and its own server-rail selection language. The palette, typography
and spacing live in `crates/ui/src/design.rs`; every view resolves colours through
`design::palette(ui)`.

## Theme tokens and presets

The `Palette` carries surface roles: `base` (title strip and server rail), `sidebar`
(channel and member lists), `chat`, `raised` (composer, cards, search field, popovers), `hover`,
`selected`, `border`, `text_strong`/`text`/`muted`, `link`, `accent` (Serein azure `#1a72e8`),
presence
colours, mention colours and an optional two-stop `backdrop` gradient. `canvas` and `surface`
remain as aliases of `chat` and `sidebar` for older call sites.

A process-wide `Variant` recolours the whole application on top of egui's light/dark preference:

| Preset | Surfaces |
|---|---|
| Serein | House neutral greys: dark (`#0e0e10` / `#141416` / `#18181b` / `#202023`) or light (`#e4e4e7` / `#f2f2f4` / white), following System/Light/Dark |
| Eclipse | Deep black surfaces for OLED displays |
| Slate | Lighter blue-grey surfaces (`#1b1f2a` / `#262b38` / `#2c3140`) |
| Nightfall, Ember, Verdant, Afterglow | Gradient backdrop painted under translucent dark surfaces |

Gradient presets paint a full-window mesh in the background layer each frame and use
translucent panel fills; they always use dark text. Presets are chosen from the account card's
settings menu (swatch row) and persist in the application-wide SQLite `theme_variant` row next
to the light/dark appearance; unknown keys fall back to Serein. The keys written by earlier
builds (`onyx`, `ash`, `midnight-blurple`, `crimson-moon`, `forest`, `sunset`) still resolve to
their renamed presets, so a stored preference survives the rename. `--demo --demo-theme=<key>` and
`--demo-light` open fixtures in a preset for screenshots; `--demo-accent=rrggbb` previews a custom
primary colour.

Message cards use a thin tint only on the conversation surface when chat is translucent.
Search previews, profile code blocks, component modals and opaque component containers keep
their normal card/code fills. Pending upload cards and their preview wells retain their
palette surfaces in both message and forum composers, independently of chat transparency.

## Brand mark and server rail

The application mark is the Serein chat-wave (`assets/brand/`), not a third-party logo. Its
silhouette is rasterized into the shared icon atlas as `serein-mark` and painted wherever the
client identifies itself: the loading screen, the sign-in card and its button, the login header
and the Direct Messages tile at the top of the server rail.

Server tiles rest as circles and morph to a squircle (29% radius) when hovered or selected.
Selection and unread state are shown by `notifications::rail_indicator`: a 4px accent pill at the
rail edge that grows from an unread tick to a hover and then a selected height. Controls use an
8px widget radius, 10px menus and 14px windows; dialogs and the settings modal use 16px, cards
10px and the composer 12px, with soft offset shadows (windows 0/18/56, popups 0/10/30).

## Motion

All motion lives in `crates/ui/src/motion.rs`, moves paint only (layout, focus and hit areas
stay put), and is governed by the built-in **Animations** plugin (`built_in_plugins::ANIMATIONS`,
enabled by default in Settings → Plugins).

### Animations plugin & `Fx` gating

Every animation site passes a [`motion::Fx`] category to `motion::on(ctx, fx)`,
`motion::duration(ctx, fx, base_seconds)`, or `motion::scaled_time(ctx, fx, scale)`:

- `Fx::Popups` — floating layer entrances/exit ghosts, tooltips, dialogs, toasts, media zoom and height reveals.
- `Fx::Highlights` — springing channel and settings highlights (`GlideGroup` / `glide`), rail pills, segmented tabs and Tab keyboard focus glide.
- `Fx::Messages` — incoming message rise, composer bars, typing indicator, search cascade and jump pills.
- `Fx::Reactions` — reaction fly arc, Kuratlielia-style reaction pills, impact spring pop, radial spark burst, rolling count, exit shrink+fade and emoji/sticker picker cells.
- `Fx::Hover` — hover wakes, press feedback, iOS switches, sliders and icon micro-motion.
- `Fx::Pages` — conversation/settings page fades, launch reveal and theme crossfade.

The public API in `motion.rs` is deliberately small:

```rust
pub enum Fx { Popups, Highlights, Messages, Reactions, Hover, Pages }

pub struct Settings {
    pub popups: bool, pub highlights: bool, pub messages: bool,
    pub reactions: bool, pub hover: bool, pub pages: bool,
    pub speed_percent: u16, // 50..=200
}

pub fn publish(ctx: &egui::Context, enabled: bool, settings: Settings);
pub fn on(ctx: &egui::Context, fx: Fx) -> bool;
pub fn speed(ctx: &egui::Context) -> f32;                 // 0.5..=2.0
pub fn duration(ctx: &egui::Context, fx: Fx, base: f32) -> f32;
pub fn scaled_time(ctx: &egui::Context, fx: Fx, scale: f32) -> f32;
```

Primitives such as `state`, `hover`, `press`, `spring`, `pop`, `pop_peak`, `glide`,
`reveal`, `arrival`, `since_seen`, `appear`, `stagger`, `shake`, `burst`, `roll`, `roll_held`
and `paint_roll` all take an `Fx` and scale their timing by `speed(ctx)`; they return the resting
value immediately when `on(ctx, fx)` is `false`.

Settings → Plugins → Animations exposes a master switch, an expandable settings drawer with a
playback speed slider (`0.5x`–`2.0x`, `motion::Settings::speed_percent` in `50..=200`, exposed
as `motion::speed(ctx)`), and per-category switches for all six `Fx` groups. Preferences persist
in `AppPreferences::animations` (`local-store`), and legacy preferences migrate with Animations
enabled and default settings. Whenever the Animations plugin is off, the category switch is off,
OS Reduce Motion sets `style.animation_time <= 0.0`, or `MELON_REDUCE_MOTION=1` is set,
`motion::on(ctx, fx)` returns `false`, durations become `0.0`, and every widget snaps instantly
with zero animation cost.

### Built-in effects & foreground overlays

- **Floating layers (`motion::Layers`)**: every floating layer (menus, context menus, popovers,
  tooltips, windows, dialogs, toasts) grows in from its anchor with an exponential ease-out: menus
  from their top edge at 94% scale, dialogs from their centre while rising 12px, the modal
  backdrop fading without scaling. A closed layer leaves a ghost of its last frame that fades and
  shrinks for `0.18 s / speed`. Registered once as an egui plugin so new popups get it
  automatically.
- **Sliding highlights (`motion::glide`, `GlideGroup`)**: the selected channel and settings pages
  share one highlight that springs between rows; its leading edge runs ahead of the trailing one,
  stretching smoothly in flight.
- **Pill Morph Tabs (`crates/ui/src/pill_tabs.rs`)**: segmented capsules (`pill_tabs`) and the
  settings navigation rails (`vertical_pill_tabs`) share one active pill that springs between
  items, its leading edge running ahead of the trailing edge so it stretches in flight and settles
  on the chosen item. The track is a hairline capsule over a glass-aware fill, labels cross-fade
  from muted to high contrast, hover leaves a soft wake, arrow keys, Home and End move the
  selection, and a focus ring follows keyboard focus. Horizontal bars flow onto extra rows instead
  of overflowing; idle bars request no repaints. Friends, server settings, the server role editor
  and the emoji picker use the horizontal form.
- **Hover, press & switches**: hover fills light at once and trail off; presses compress briefly;
  switches are iOS-style with an accented track and an overshooting sprung knob.
- **Pages & messages**: newly opened conversations and settings pages fade and rise into place;
  live incoming messages rise 22px into the timeline.
- **Foreground flying-sprite overlay (`FlySpec`, `FlySprite`, `spawn_fly`, `eval_fly_arc`)**:
  rendered by `motion::Layers::on_end_pass` on `egui::Order::Foreground` (above open popups and
  never clipped by row bounds) using state stored in `ctx.data`. Targets report their current
  screen rect via `report_target` (plus optional viewport bounds via `report_viewport`). When the
  user picks a reaction from the emoji picker, hover quick-react bar, or double-click, the sprite
  flies from the clicked cell along a smooth cubic Bezier arc with `ease_out_back` overshoot,
  scaling up ~1.35x mid-flight and back down to target size with subtle rotation tilt. It tracks
  the live target chip (or the message's next-chip insertion slot if the chip does not exist yet);
  if the target message is scrolled off-screen, it arcs toward the nearest timeline edge and fades
  out cleanly.
- **Impact pop, radial spark burst & rolling counter (`spawn_burst`, `pop_impulse_velocity`, `roll`, `roll_held`, `paint_roll`)**:
  on impact (or direct reaction toggle), the target pill performs a crisp spring pop (`1.0 -> 1.24 -> 1.0`),
  emits an unclipped foreground radial spark/particle burst + soft expanding ring around the chip,
  and rolls the count digit vertically (old digit slides up and fades out while the new digit rises
  in from below, reversing on decrement).
- **Kuratlielia-style reaction pills & exit shrink+fade (`spawn_exit_pill`)**: reaction chips use
  full pill corners, smooth spring hover lift/scale, a glowing active accent border and tint when
  `me` is true, tactile spring press, a quick-add `+` reaction pill, and a foreground shrink+fade
  ghost when a reaction is removed, so a disappearing chip never vanishes abruptly.

### Zero-idle-CPU rules

- Every motion primitive (`spring`, `pop`, `roll`, `burst`, `reveal`, `Layers` popups/ghosts,
  flying sprites, foreground bursts and exiting pills) calls `ctx.request_repaint()` **only**
  while an animation is actively advancing (`age < duration` or spring delta/velocity above its
  settle threshold).
- Completed entries are pruned immediately in `on_end_pass`; when nothing is animating or when
  `motion::on(ctx, fx)` is `false`, state stays empty and **zero** repaints are requested (0%
  idle CPU).

## Typography

Inter (Regular, Medium, SemiBold; SIL OFL 1.1) leads proportional text; egui's default faces and
the bundled Noto CJK/Arabic fallbacks follow in every family. egui has no synthetic bold, so
`design::semibold`/`design::medium` select the heavier families for author names, headings,
channel names and uppercase 12px eyebrows. Body is 15px, small 12px. Until `fonts::install`
marks a context, the weight families resolve to the default face so headless tests never
reference an unknown family.

Appearance → Typography can import one TTF or OTF file up to 8 MiB, apply it immediately,
or reset to Inter. The selected face leads all proportional families; variable fonts use
400/500/600 weights while static fonts retain their supplied weight. Code stays monospace,
and bundled/system missing-glyph fallbacks remain available. A bounded local copy survives
restart and logout; import and persistence failures leave the current font in use.

Text is rasterized by egui on the CPU as grayscale coverage, not by DirectWrite or Core Text.
That cannot reproduce ClearType. `design::apply` turns TrueType hinting off and sub-pixel
binning on. Dark mode remaps coverage with `FontColorTransferFunction::Gamma(0.5)`. Light
mode leaves the transfer function off. Inter faces set `FontTweak.hinting` to `Some(false)`.
The bundled faces remain upstream's hinted TrueType builds. See `assets/README.md`.

Each ramp suits text that contrasts with its appearance: light on dark in dark mode, dark on
light in light mode. While a theme's accent text falls on the far side of its accent, such as
black on a light purple, `design::ink_family` lays out text on that fill in twin faces that
carry the other ramp, so labels keep the designed weight instead of the ramp for the wrong
polarity. The twins share their sources' bytes, lay out exactly like them and are published
only while such a palette is active.

## Layout

- 36px title strip (`base`): hidden native title bar on macOS with traffic lights inline, centred
  context title, session status text and an OFFLINE PREVIEW / EXPERIMENTAL pill. Eframe centres the
  native macOS buttons in the active title strip every frame, including after resizing or zooming;
  sign-in and login use their taller headers. Windows renders native-fidelity caption buttons
  (minimize, maximize/restore, close) flush in the top-right corner, and resize hit testing excludes
  the caption area so corner clicks hit Close. Windows and macOS General settings can hide the app strip
  and use native window decorations instead. Linux always omits the app strip and defaults to system
  decorations, with the Adwaita Wayland fallback on GNOME. General → Window can hide Linux decorations
  immediately for tiling window managers; the device preference also applies at startup.
- 72px server rail (`base`): 48px home button and server icons (circle, rounded square when
  hovered/selected), white edge pill (8px unread, 20px hover, 40px selected), red mention badges.
- The lists and conversation share one rounded surface beside the rail. Channel sidebar
  (240px default, resizable): 48px header with the server name, category eyebrows with chevrons,
  32px rows with `#`/speaker/forum/thread glyphs, `selected`/`hover` fills, unread edge pill,
  mention badge; DM rows are 44px with 32px avatars, and ease to 56px while MessagePeek's
  latest-message line is shown. Forum rows open their post archive.
  Account card at the bottom (`raised`, avatar with presence dot, name, status, settings gear).
- Conversation header (48px): channel glyph or DM avatar, semibold name, then icon buttons
  (reload, threads/archive, pins, member list toggle), a 144px search field and DM call/voice
  controls. A thin notice strip appears only for loading/stale/archive/history states.
- Search → More filters → Date uses removable calendar rows. Before and After can be
  combined into a range. During matches one day, with UTC boundaries consistent with
  typed date filters. Date changes take effect when Apply filters is selected.
- Timeline: 16px gutters, 40px avatars, content at 72px, medium-weight author names, 12px muted
  timestamps, `hover` row highlight, date dividers with a centred label, red "New messages"
  divider, floating hover toolbar overlapping the row above. Normal hover follows quick
  reactions → Translate → Add Reaction → Edit → Reply → More. Shift hides quick reactions and More
  and exposes Copy ID/Link, Mark Unread, Pin, Reply, Translate, Add Reaction, Edit, Forward, then a
  red Delete. Right-click and Shift+F10 retain the full menu in either mode. Copy message stays in
  that menu. Translate hands at most 2 KiB of the selected text to the ordinary external-link
  confirmation flow for Google Translate in the user's browser; Serein does not make a translation
  request itself. A bookmark is not shown because Serein has no bookmark store/service path.
- Composer: rounded `raised` bar with attach (+), placeholder `Message #channel`, emoji picker
  and send icons; a character counter appears within 200 characters of the limit.
  Typing `@game` offers a game-search option. Selecting it leaves an `@game` filter chip
  and opens a scrollable catalog above the composer; names match case-insensitively by
  prefix and substring, including multiword names. Click, Tab or Enter inserts a game
  name/icon chip while retaining the application reference in the editor's text model.
  Arrow keys select results and Escape dismisses the picker. Loading, no matches and an
  unavailable catalog have explicit states; Retry (or Enter in the failed picker) retries
  a failed lookup. Empty or loading results leave Enter available to send the draft and
  Tab available for normal focus navigation. The catalog also resolves game references
  in messages and reply previews.
  Leading `@silent` is offered in autocomplete for new messages and shows a quiet-send
  indicator below the editor; confirmed messages carrying the suppression flag show the
  same indicator. `@time` opens a native timestamp dialog without sending or changing the
  draft. Date, time and an explicit UTC offset start from the current local clock. The
  dialog offers the default timestamp format and all nine documented Discord styles, with a local
  preview and raw syntax. Insert replaces only the original shortcut in the unchanged
  draft; Cancel/Escape preserves it. Conversation, account or edit-target changes close
  the dialog. The shortcut also works while editing a message; `@silent` remains literal
  in edits and is not suggested there.
  Escape that nothing else claims (no overlay, popup, picker, edit, reply or other focused
  field) marks the open channel read, clears the New Messages bar and returns to the present.
- Member list (240px): ONLINE/OFFLINE eyebrows with counts; group DMs show a localized
  Members — N heading including the current account, updated with participant changes. 42px rows with
  presence dots, custom status and hover fill; opens a Members window on narrow layouts.

Confirmed empty guild text, announcement and thread histories show a welcome above the
composer: a circular channel-kind icon, a wrapped semibold channel heading and a short
description, using the active palette. Loading, unavailable, incomplete and historical
pages keep their existing status treatment; pending messages suppress the welcome.
`--features demo -- --demo --demo-empty-channel` previews this state offline;
`--demo-empty-channel-long` exercises a long Unicode name and `--demo-light` selects light mode.

Loading states are skeletons from `crates/ui/src/skeleton.rs` that breathe slowly (still under
Reduce Motion): one fill colour (card and
panel frames and form controls use fixed lighter tints of it, so the data on them stays
legible), the real headings kept, and one accessible label per region. Action and media spinners
remain. Avatars, server and group icons, badges, role and app icons, game covers and banners
show a neutral placeholder while their image downloads, and initials, the generic glyph or the
fallback colour only once the image failed or stalled for 30 s.

`--demo-loading` leaves every fixture fetch unanswered, so loading states stay on screen; it also
withholds the synthetic artwork (avatars, icons, badges, covers, banners) and keeps open profile
cards loading. It combines with the surface flags (e.g. `--demo-pins`, `--demo-gifs`,
`--demo-server-settings`). `=partial` instead keeps the latest history page and the first People
rows with their artwork, so only older history and further People rows stay pending.

Channel references and bare Discord message links share one inline pill. The leading icon
distinguishes text, announcement, voice, thread, forum, forum post, direct and group
conversations; message links append a chevron and message glyph, or the post name for forum
posts, and links to another joined server lead with its icon and name. Pills wrap like text,
keep one hit region per row and one keyboard stop, and expose a localized accessible label.
Destination names come only from metadata the session may view and read; hidden or unknown
targets show `unknown-channel` or `unknown-conversation`. Untrusted names are sanitized and
bounded before layout. Masked links retain their text, inline/fenced code stays literal, and
hidden spoilers remain concealed. Drag selection copies a link pill's original URL, and two
adjacent copies of the same URL stay separate. Click, Enter and Space activate native
navigation; the timeline centers and briefly highlights the exact target.
`--features demo -- --demo --demo-message-links` exercises these states with an offline
fixture; `--demo-light` selects the light appearance.

Icons are [Phosphor Icons](https://phosphoricons.com) 2.1.1 (MIT) in the fill/bold weights,
rasterized once into `assets/icons/atlas.png` (37 white glyphs in 64px cells) and tinted at
draw time by `crates/ui/src/icons.rs`; there is no icon font. Standard icon buttons use a 70%
glyph/hitbox ratio (20px on a 28px button), quick reactions use 22px idle/24px hovered glyphs,
and Delete uses its semantic danger color. `style.icon_size` scales shared glyphs by a bounded
16–24px baseline without resizing hit regions. Provenance and the regeneration command are in
`assets/icons/README.md`. The profile popout keeps its 300px Discord-style card.

Shortcut capture also accepts egui's browser, media and system keys, including Caps Lock,
Pause and the macOS Fn key, when the OS delivers them to the focused window. These bindings
persist through the existing device settings. Global availability remains limited by the
native shortcut adapter; unsupported global bindings continue to work while Serein is focused.

Voice follows Discord's call screens: a black stage with 80px participant avatars (DM calls,
above the conversation) or 16:9 tiles with name badges (guild channels), a bottom control bar
of dark pills (mute with settings chevron, camera, screen share, activities, soundboard, more)
and a red hang-up button, a green "In a call" badge in the header, mute/deafen toggles in the
account card, and a "Voice Connected" panel above it while connected. While this device's
screen share is capturing, a live section above "Voice Connected" shows the source, chosen
height/frame rate and a stop control. Activities and soundboard are shown disabled.

Settings > Chat also offers an original native adaptation of Equicord's `noBlockedMessages`
behavior (upstream reference `0d4da19faff378b7f62fd7fd31e78499a5e03e5b`, GPL-3.0-or-later), not
its renderer patches or another restrictions manager. The default-off preference filters visible
rows from known blocked authors through the existing bounded timeline iterator; a second option
includes known ignored authors. It covers thread starters and removes the row from virtual-list
measurement rather than leaving blank space. Unknown relationship state stays visible, retained
messages are unchanged, and unread/read behavior is not rewritten. Both choices are device-local
and survive restart; no new endpoint, account list, per-message ID store or server write exists.

With the preference off, consecutive messages from known blocked (or ignored) authors fold into
one Discord-style row: an eye-slash glyph in the avatar column, muted "N Blocked Messages" text,
an em dash and a link-colored "Show messages" action that becomes "Hide messages" while the run
is open above its messages. The bar keeps its place on screen when a run opens or closes, day and
"New messages" dividers end a run, and opened runs reset when the channel changes.

## Verification notes

Native macOS captures at 1120×760 in Serein dark, Eclipse, Slate, Nightfall and light were
inspected on September 10, 2026 with the offline fixtures (`--demo`, `--demo-chat`,
`--demo-notifications`, `--demo-voice`). Keyboard reachability of channel rows, the forum row,
toolbar actions and members is covered by headless egui tests. Screen-reader/IME behaviour and
Windows/Linux rendering (including the inline title bar, which is macOS-only) remain unverified.
Palette contrast is asserted by a unit test for every opaque preset: body text ≥ 7:1 on `chat`,
muted text ≥ 4.5:1 on `sidebar`, accent text ≥ 4.5:1 on `accent`. Gradient presets are not
contrast-certified because their surfaces are translucent.

The empty-channel welcome was inspected natively on Ubuntu 26.04.1 at 1120×760
and at 760×520 with a long Unicode name in light/dark mode. The committed pair
uses an isolated Xvfb display; the offline composer was also exercised by typing
and pressing Enter, which replaced the welcome with the synthetic message.

Server Notification Settings are available from the server dropdown and server
icon context menu, independently of administrative Server Settings. The shared
modal uses four radio choices, mute and mention-suppression switches, and an
explicit Save changes action. The content scrolls in short/narrow viewports while
the footer remains accessible. `--demo --demo-chat --demo-server-notifications`
with `--features demo` opens the synthetic editor without contacting Discord.

Poll cards follow the desktop layout shown in Discord's
[Polls FAQ](https://support.discord.com/hc/en-us/articles/22163184112407-Polls-FAQ):
a question above stacked, left-aligned answer rows, right-edge selection circles
and checkmarks, separate vote counts and percentages, and a compact vote/expiry
footer. The card spans up to 472px including padding. Long answers wrap while
their selection markers stay aligned; narrow result rows put tallies beneath the
answer. Colors continue to resolve from the active Serein palette.

Open poll creation from Create a poll in the composer's `+` menu.
The creation dialog uses uppercase field labels, inset question/answer fields,
answer removal icons, a duration row and a separate footer with multiple-choice
and Post controls. Its content scrolls while the footer remains available. Escape,
the close icon and a backdrop click dismiss an idle editor; a pending submission
keeps it open. Unknown results and expired but unfinalized polls retain explicit
status text. `--features demo -- --demo --demo-polls` previews the fixture offline.
