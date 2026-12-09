# Handoff: Melon Discord (2026-12-04)

Fork of Serein (Rust/egui Discord client) at `/Users/jass/discord/serein`. Nothing is committed.
Read `AGENTS.md` first. Never enter the user's credentials or do their login.

## What the user asked

1. Check whether the earlier AI finished: client made, "all Vencord features", good customization.
2. Restart-after-login check, release zip/DMG/notarization, theme editor, performance dashboard,
   safe mode, and the Vencord gaps PermissionsViewer, ServerInfo, ShowMeYourName,
   MessageLogger edit history, MemberCount.
3. "I only see 8 plugins" in the app.
4. Make the menus look like their bot dashboard: `/Users/jass/dcbot/DESIGN.md` and
   `/Users/jass/dcbot/src/dashboard/public/app.css` ("Melon at night").

## Audit answer

Not all Vencord features exist. `PLUGIN_COMPATIBILITY.md` has 377 entries: 263 not started.
The theme editor already existed upstream (`crates/ui/src/theme_editor.rs`).

## Done this session (built and unit-tested, not committed)

- **Plugins page** (Settings > Customization > Plugins), `crates/ui/src/built_in_plugins.rs`:
  28 switches with Vencord names, search, "N OF 28 ON" count, saved in
  `AppPreferences.built_in_plugins` (`crates/local-store`), applied in
  `apps/desktop/src/app_settings.rs`. This replaces the "8 plugins" view.
- **ServerInfo and PermissionsViewer**: `crates/ui/src/server_info.rs`. Items "Server info" and
  "View permissions" in the server header menu and rail right-click menu (`server_menu.rs`,
  `guild_folders.rs`).
- **ShowMeYourName**: `@username` beside display names in `timeline.rs`.
- **MemberCount**: "N online · M members" header in the member list (`lib.rs` `member_rows`).
- **MessageLogger edit history**: `crates/session-cache` keeps up to 8 earlier versions per
  message (bounded); drawn struck through under the message in `timeline.rs`.
- **PerformanceOverlay**: `crates/ui/src/performance.rs` (FPS, UI build ms, memory via
  `platform::memory::footprint_bytes`, messages).
- **Safe mode**: `--safe-mode` flag or `MELON_SAFE_MODE=1`; turns off extensions, themes and
  built-in plugins for that run only; buttons on the Plugins page; bar at the bottom.
- **Dashboard look** (`design.rs` `melon_night()` palette and more): void/soil/panel colors,
  rind-deep rail, square 42x24 switch (void + stone thumb off, rind-mid + bone thumb on),
  mono uppercase labels, square settings nav and channel rows with hairline ring, 4 px
  rind-pale rail bar, 6 px server icon corners, square sidebar and account card, 2 px
  composer and search, plugins in one bordered group with hairlines, floating overlay panel.
  Removed the now unused `paint_left_rounded_surface` and its test.

## Verified

- Before the last restyle round: `cargo test -p ui --lib` 639 passed, 4 ignored;
  local-store 34 passed; session-cache 12 passed; platform footprint test passed;
  `scripts/build-melon.sh` built, signed (`ddkfi`) and verified `dist/Melon Discord.app`.
- Visual check through `apps/desktop/examples/ui_snapshot.rs` (renders demo screens offscreen
  to PNG, because macOS Screen Recording is not granted to Claude):
  ```sh
  cargo rustc --locked -p serein --features demo --example ui_snapshot -j 4 -- \
    -L native=/Library/Developer/CommandLineTools/usr/lib/swift/macosx
  ./target/debug/examples/ui_snapshot <out dir>
  ```
  Checked: main view, Plugins page, server menu, Server info dialog, View permissions dialog,
  overlay. All render. The last restyle round compiles. Delete this example before a release
  if it is not wanted.

## Session 2 (2026-12-04): Apple-style motion and shape

User asked for "animations for everything", smooth and Apple-like, using smoothui
(github.com/educlopez/smoothui) as the reference. smoothui is React/Motion, so its ideas were
ported to egui, not its code. The green Melon palette stays; the square dashboard shapes were
replaced with rounded Apple ones. Details in `docs/design.md` > Motion.

- `crates/ui/src/motion.rs`: springs, `glide`/`GlideGroup` (shared sliding highlight),
  `hover`, `paint_mark`/`slide`, and the `Layers` egui plugin (entrance scale/rise for every
  popup, menu, tooltip, dialog and toast, plus fading exit ghosts). Installed in `design::apply`
  except under `cfg(test)`. Two tests in `motion::tests`.
- Sliding highlight: channel list (`categories.rs`), settings, server settings and channel
  settings navigation. iOS switch shared by settings and extension cards
  (`design::paint_switch`). Page, conversation and live-message rise.
- Radii back to rounded (widgets 8, menus 10, windows 14, dialogs 16), softer shadows, round
  close button, rounded lists surface restored (with its regression test), server icons morph
  circle to squircle again, mono "costume" labels removed (eyebrows are semibold proportional).
- Verified: `cargo test -p ui --lib` 641 passed, 4 ignored (one run hit an intermittent failure in
  `markdown::tests::mass_mentions_render_as_pills_only_for_exact_plain_tokens`; it passes alone
  and in 3 reruns, shared theme globals). `cargo clippy -p ui --all-targets -D warnings` clean.
  Offscreen frames mid-animation via `ui_snapshot` (files `m1`..`m6`). Signed debug app
  rebuilt and launched in `--demo` for 8 s: no panic, 0% CPU when idle.
- Not verified by eye in the real window (no Screen Recording permission), not verified with
  a live account (message arrival needs real incoming messages).
- Item 8 (dashboard fonts) dropped on purpose: the user now wants an Apple look; Inter stays.

## NOT verified / still to do

1. **Done:** post-restyle UI tests passed (638 passed, 4 ignored).
2. **Done:** inspected the offscreen performance overlay.
3. **Done:** rebuilt and verified the signed local app.
4. Release packaging partly done (session 2): `dist/release/Melon Discord.app` (release, keychain login, signed `ddkfi`) and `dist/release/Melon-Discord-macOS.zip`. DMG failed: `hdiutil create` returns "Resource busy" from Claude's shell, even unsandboxed; run it from the user's own Terminal. Notarization still needs the user's Developer ID. Was: Release build, then zip with `ditto -c -k --keepParent` and DMG
   with `hdiutil create`. Notarization needs the user's Apple Developer ID; they must do it.
5. Restart-after-login: the user logs in themselves in the built app, quits, relaunches, and
   confirms the session restores. Safe-mode relaunch is also untested (restart is off in `--demo`).
6. MessageLogger edit history and MemberCount need a live account to see for real (demo has no
   account and no member list).
7. New UI strings are English only (only `page-plugins`/`description-plugins` are translated).
8. Fonts not matched: the dashboard uses Space Grotesk, JetBrains Mono and the Melon Craft pixel
   font (`/Users/jass/dcbot/src/fonts`, `.../public/fonts/melon-craft.woff2`; woff2 must be
   converted to TTF for egui). Settings close button is still round; title bar is rind-deep.
9. **Done:** updated progress, plugin compatibility, known issues and the test report.
10. Full `cargo xtask check` never run.
