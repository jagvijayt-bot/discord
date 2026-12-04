# Melon Discord branding audit

**Date:** 2026-12-04
**Repository:** `/Users/jass/discord/serein`
**Target:** personal macOS build, renamed from **Serein** to **Melon Discord**
**Constraint honoured:** this task did not modify application code. All new files from this task
are under `docs/melon/`. Unrelated uncommitted edits already present in the working tree were
left untouched.

---

## Summary

- **Canonical logo:** `/Users/jass/melondev.shop/brand/melon-mark.svg` — a 96×96 vector,
  pixel-art isometric melon cube, transparent background, 192 flat-colour polygons. The same
  file exists byte-for-byte in `/Users/jass/melondev-main/brand/`.
- **Icons delivered:** `docs/melon/branding/melon-icon-1024.png` and
  `docs/melon/branding/melon-icon-rounded-1024.png`, both 1024×1024 RGBA and verified non-blank.
- **Audit size:** before this audit, `grep -ril serein` (excluding `target/`, `.git/` and this
  new folder) matched **426 files**. The English catalog has **57 user-facing strings** containing
  the name; all 15 locales are affected (784 bare `Serein` tokens plus inflected forms).
- **Key finding:** most hits are upstream attribution, fixture data, comments or functional
  identifiers that must stay. The required chrome changes are concentrated in about 30 source
  files, 15 locale catalogs, `packaging/macos/`, and `tools/xtask`.

---

## 1. Canonical Melon logo

### 1.1 Candidate inspection

Both owner brand directories contain the same four files, and corresponding files are
byte-identical. MD5 values were computed with `md5`.

| Path | Kind | Size / viewBox | MD5 | Verdict |
|---|---|---:|---|---|
| `/Users/jass/melondev.shop/brand/melon-mark.svg` | SVG, transparent background | 96×96 viewBox, 16,612 bytes | `4d50f95756e7d15bd1d9e3b37c450695` | **Chosen** |
| `/Users/jass/melondev-main/brand/melon-mark.svg` | SVG, identical copy | 96×96 viewBox, 16,612 bytes | `4d50f95756e7d15bd1d9e3b37c450695` | Equivalent fallback |
| `/Users/jass/melondev.shop/brand/favicon.svg` | SVG, byte-identical to the mark | 96×96 viewBox, 16,612 bytes | `4d50f95756e7d15bd1d9e3b37c450695` | Same artwork; not a second logo |
| `/Users/jass/melondev.shop/brand/melon-logo.svg` | SVG wordmark lockup | 345×96 viewBox, 21,440 bytes | `530067243e74546ed97071c39e8ea489` | Not suitable as an app icon; use only for wide lockups |
| `/Users/jass/melondev.shop/brand/melon-logo-onvoid.svg` | Lockup plus `#080c09` background | 345×96 viewBox, 21,502 bytes | `5c0d1b2bc7424fa68d95deec89eb720c` | Same lockup with a background; source of the background colour |
| `/Users/jass/melonclienttr/extracted/assets/gnix-client/icon-512.png` | PNG 512×512 | 512×512 RGBA | — | **Rejected**: blue-gradient “G” for GNIX, not the Melon mark |

The live site confirms `melon-mark.svg` is the brand mark:

- `index.html:33` uses `/brand/favicon.svg` as the favicon.
- `index.html:59` declares `https://melondev.shop/brand/melon-mark.svg` as the organisation logo
  in JSON-LD.
- `index.html:119` and `index.html:530` render `/brand/melon-mark.svg` as the header mark.
- The JSON-LD organisation name is “Melon” (`index.html:57`).

### 1.2 Why this file

- It is the real owner artwork, not a reconstruction. The two brand directories and the favicon
  are byte-identical, so there is no version ambiguity.
- It is a true vector: 192 `<polygon>` elements with flat `fill` values, no `<image>`, `<text>`,
  font, filter, mask, external reference or embedded raster. The whole 0–96 viewBox is used.
- Every vertex is on a multiple of 3 units in a 96-unit box, and `shape-rendering="crispEdges"`
  is set. At 1024 px, one unit is `1024/96 = 10.666…`, so 3 units is exactly 32 px. The mark can
  therefore be rasterised at 96 × integer scales with no resampling blur.
- It is the transparent mark rather than the wordmark. The 345×96 lockup would be unreadable at
  Dock and menu-bar sizes; the square mark is the correct icon subject.
- The palette is directly available from the source: `#080c09` on-void background, greens
  `#152b12`, `#1c3b19`, `#23491f`, `#2e531e`, `#4e8b32`, `#557d2f`, `#8fd14f`, flesh
  `#892736`, `#b13c4b`, rind `#bec4a9`, outline `#150e09`.

**What is missing:** there is no high-resolution raster of the Melon mark anywhere in the three
owner directories. Only the SVG exists; the only 512 px PNG is the unrelated GNIX icon. That is
not a blocker because the SVG is the highest-quality source. The delivered 1024 px PNGs are
faithful renders of it, not upscales.

---

## 2. Delivered macOS icon candidates

### 2.1 Files

| File | Dimensions | Mode | Alpha | SHA-256 |
|---|---:|---|---|---|
| `/Users/jass/discord/serein/docs/melon/branding/melon-icon-1024.png` | 1024×1024 | RGBA | Fully opaque; full-bleed `#080c09` | `88c1d246fbf7967d80abc5dc86b046e6e33a71539ac4555d4487a98702b7be6a` |
| `/Users/jass/discord/serein/docs/melon/branding/melon-icon-rounded-1024.png` | 1024×1024 | RGBA | Transparent outside the plate | `85c7e463cda6e922c59d97508fcb92dbe55ab04e2734764ee475394fd36ae5da` |

Construction:

- **Full-bleed:** 1024×1024 background `#080c09` (taken from `melon-logo-onvoid.svg`), with the
  mark drawn at **864 px** (9 px per source unit), centred at 80 px margin. All vertices land on
  integer pixels, so every edge is crisp.
- **Rounded:** 1024×1024 transparent canvas; an **824×824** plate at `(100,100)` with corner
  radius **185 px** (the usual Big Sur/macOS proportion), filled `#080c09`; the mark is drawn at
  **672 px** (7 px per source unit), centred. The plate mask is supersampled 4× and downsampled
  with Lanczos so the rounded corners are antialiased; the mark itself is drawn after the mask,
  so it stays pixel-crisp.

### 2.2 Tooling actually used

Checked on this machine:

| Tool | Result |
|---|---|
| `rsvg-convert` | Not installed |
| ImageMagick (`magick` / `convert`) | Not installed |
| Inkscape | Not installed |
| `qlmanage` | Present, renders 1024 PNG but **flattens transparency to white** (alpha min/max 255/255) |
| `sips` | Present; cannot rasterise SVG |
| Python Pillow 13.0.0 | Present |
| Python cairosvg | Not installed |

Because `qlmanage` destroys the transparent background and no SVG rasteriser is installed, the
mark was rasterised with Pillow from the SVG’s 192 polygons. This is exact for this artwork: the
SVG contains only polygons, and integer scaling preserves the pixel-art edges. The generator
lived in the session temp directory and was deliberately not added to the repository.

### 2.3 Verification

- `sips -g pixelWidth -g pixelHeight` reports `1024 × 1024` for both files, format `png`,
  `hasAlpha: yes`.
- Pillow alpha counts:
  - full-bleed: **1,048,576 opaque**, 0 transparent, 0 partial; alpha bbox `(0,0,1024,1024)`.
  - rounded: **645,121 opaque**, **393,332 transparent**, **10,123 partial**; alpha bbox
    `(97,97,927,927)` (the extra 3 px is the antialiased corner fringe).
- Non-blank check: the full-bleed image has 12 unique RGB colours, the rounded image 13; the
  centre pixel of both is `(28,59,25,255)`, inside the melon’s dark green side.
- Both files were opened and visually inspected. The full-bleed version is a clean dark-green
  square with the cube centred; the rounded version has a standard macOS plate, transparent
  corners, and the cube fully inside the safe area.
- Downscale spot check at 16, 32, 64 and 128 px: the face and rind remain recognisable down to
  32 px; at 16 px the face is necessarily soft but the silhouette and green/red split remain.
  No simplified second mark was invented.

### 2.4 Icon use

- For the macOS `.app`, use the **rounded** file as the master 1024 layer. Build
  `MelonDiscord.iconset` with `sips` at 16, 32, 128, 256, 512 and their @2x sizes, then
  `iconutil -c icns`.
- The full-bleed file is the clean square master for platforms that apply their own mask, and for
  future DMG/volume artwork if one is added.
- The repository currently has **no DMG pipeline**: `xtask` stages a `.app`, `packaging/macos`
  signs it, and `.github/workflows/release.yml` zips it with `ditto`. There is nothing to rename
  for a DMG. `Casks/serein.rb` is a frozen upstream cask and must not be edited (see §5).

---

## 3. Proposed identity

The owner controls `melondev.shop`, so the bundle identifier is reverse-DNS under that domain.
Every identifier below is deliberately different from Serein so both applications can be
installed, signed in and launched at the same time.

| Concern | Current | Proposed | Notes |
|---|---|---|---|
| Display name | `Serein` | `Melon Discord` | Window title, About, menu, notifications |
| Short name | `Serein` | `Melon` | Theme label and tight spaces only |
| Bundle identifier | `cz.viceverse.serein` | `shop.melondev.melondiscord` | macOS LaunchServices, TCC, notifications, signing |
| Development bundle id | `cz.viceverse.serein.development` (used only as a single-instance string today) | `shop.melondev.melondiscord.development` | Keep the same `.development` convention |
| Executable | `serein` | `melon-discord` | Optional phase 2; see §6 |
| Cargo package | `serein` | `melon-discord` | Optional phase 2 |
| App bundle | `Serein.app` | `Melon Discord.app` | Space is valid; quote every shell path |
| Data directory | `serein` / `serein-development` | `melon-discord` / `melon-discord-development` | `~/Library/Application Support` on macOS |
| Data override env | `SEREIN_DATA_DIR` | `MELON_DISCORD_DATA_DIR` | Do **not** read the old variable: it would point at Serein’s data |
| Keychain service | `cz.viceverse.serein` | `shop.melondev.melondiscord` | Existing Serein login is not visible; re-login expected |
| Keychain accounts | `discord-session`, `discord-session.development` | unchanged | Account names are not the service; keeping them avoids needless churn |
| Notification title | `Serein` | `Melon Discord` | Generic alert and Linux app name |
| macOS notification identity | Bundle id (implicit) | `shop.melondev.melondiscord` | Permission is requested again for the new identity |
| Windows AUMID / toast id | `cz.viceverse.serein` | `shop.melondev.melondiscord` | Used by `Toast::new`, `CreateToastNotifierWithId`, history clear |
| Windows shortcut | `Serein.lnk` | `Melon Discord.lnk` | Must match the AUMID shortcut |
| Linux desktop id | `cz.viceverse.serein` | `shop.melondev.melondiscord` | Desktop file name, `StartupWMClass`, notification hint |
| Single-instance id | `cz.viceverse.serein` / `.development` | `shop.melondev.melondiscord` / `.development` | Windows event and Linux socket; keeps both apps independent |
| macOS startup label | `cz.viceverse.serein.startup` | `shop.melondev.melondiscord.startup` | Distinct LaunchAgent plist |
| Windows Run value | `Serein` | `Melon Discord` | `HKCU\...\Run` value name |
| Log files | `serein.log`, `serein.1.log` | `melon-discord.log`, `melon-discord.1.log` | Data directory contents |
| Log fallback folder | `serein-logs` | `melon-discord-logs` | Temp fallback |
| Diagnostics file | `serein-diagnostics.txt` | `melon-discord-diagnostics.txt` | Save dialog default name |
| Icon files | `Serein.icns`, `Serein.icon` | `MelonDiscord.icns`, `MelonDiscord.icon` | `CFBundleIconFile`/`CFBundleIconName` |
| Version label | `Serein 0.1.0` | `Melon Discord 0.1.0` | Settings footer and Updates page |
| Theme label | `Serein` | `Melon` | Single-word theme picker label |
| Font families | `Serein Custom`, `Serein Name …` | `Melon Custom`, `Melon Name …` | Phase 2; persisted settings need an alias |
| Update source | `ViceVerse-cz/Serein` releases | **Disabled** for the personal build (recommended) | See §4.4 |

### 3.1 Coexistence and migration

- **Separate bundle id** is what makes macOS treat the two apps as different applications. A
  different display name alone is not enough.
- **Separate data directory** avoids SQLite lock contention and cache corruption. Do not point
  Melon at `~/Library/Application Support/serein`.
- **Separate keychain service** avoids two apps fighting over the same credential item. The cost
  is that the existing Serein session token is not found; sign in once in Melon Discord.
- **Separate notification identity** means macOS asks for notification permission again and old
  Serein notifications stay under Serein.
- **Separate single-instance/startup ids** mean launching or toggling one app cannot show, focus
  or auto-start the other.
- **Optional history migration:** copy `~/Library/Application Support/serein` to
  `…/melon-discord` while both apps are closed. This carries caches, drafts and local history but
  not the keychain token. Do not keep both directories linked or shared.
- Changing the bundle id invalidates existing TCC grants (microphone, camera, screen recording,
  input monitoring). Expect fresh system prompts; this is normal and desirable.

---

## 4. Required user-facing renames

### 4.1 macOS application chrome and bundle

| File | Line | Current value | Proposed value | Risk / notes |
|---|---:|---|---|---|
| `packaging/macos/Info.plist` | 4 | `<key>CFBundleName</key><string>Serein</string>` | `Melon Discord` | Menu-bar/app name; also standard About panel |
| `packaging/macos/Info.plist` | 5 | `CFBundleDisplayName = Serein` | `Melon Discord` | Finder/Dock display name |
| `packaging/macos/Info.plist` | 6 | `CFBundleIdentifier = cz.viceverse.serein` | `shop.melondev.melondiscord` | Must match signing identity checks and LaunchAgent expectations |
| `packaging/macos/Info.plist` | 7 | `CFBundleExecutable = serein` | `melon-discord` | Only if the binary is renamed; otherwise keep `serein` |
| `packaging/macos/Info.plist` | 8 | `CFBundleIconFile = Serein.icns` | `MelonDiscord.icns` | File must exist in `Contents/Resources` |
| `packaging/macos/Info.plist` | 9 | `CFBundleIconName = Serein` | `MelonDiscord` | Must match the icon asset name |
| `packaging/macos/Info.plist` | 12 | Microphone text starts “Serein uses…” | “Melon Discord uses…” | TCC prompt text |
| `packaging/macos/Info.plist` | 13 | Screen-capture text starts “Serein uses…” | “Melon Discord uses…” | TCC prompt text |
| `packaging/macos/Info.plist` | 14 | Camera text starts “Serein uses…” | “Melon Discord uses…” | TCC prompt text |
| `packaging/macos/Info.plist` | after 14 | no `NSHumanReadableCopyright` | `Based on Serein, © 2026 Serein contributors. Melon branding © Melondev.` | Preserves upstream attribution in About |
| `apps/desktop/src/main.rs` | 636 | `eframe::run_native("Serein", …)` | `"Melon Discord"` | Hidden on macOS, visible on Linux/Windows and in some dialogs |
| `apps/desktop/src/main.rs` | 594 | `.with_app_id("cz.viceverse.serein")` | `.with_app_id("shop.melondev.melondiscord")` | X11/Wayland app id; keep in sync with desktop file |
| `apps/desktop/src/main.rs` | 3095 | `# Serein diagnostics` | `# Melon Discord diagnostics` | Report heading |
| `apps/desktop/src/main.rs` | 3183 | `"serein-diagnostics.txt"` | `"melon-discord-diagnostics.txt"` | Save-dialog default |
| `apps/desktop/src/main.rs` | 5326 | `…Restart Serein to save fonts.` | `…Restart Melon Discord to save fonts.` | Storage-failure toast |
| `apps/desktop/src/main.rs` | 5333 | `…restart Serein to restore channel preferences.` | `…restart Melon Discord…` | Storage-failure status |
| `apps/desktop/src/main.rs` | 5645 | `…in Serein's data folder.` | `…in Melon Discord's data folder.` | Plaintext-credential warning |
| `apps/desktop/src/main.rs` | 669 | `…when Serein exited.` | `…when Melon Discord exited.` | Terminal shutdown warning |
| `apps/desktop/src/main.rs` | 6508 | `Could not relaunch Serein.` | `Could not relaunch Melon Discord.` | Terminal error |
| `apps/desktop/src/sign_in.rs` | 1271, 1279 | “The Serein mark…”; `Icon::Serein` | “The Melon mark…”; `Icon::Melon` | Sign-in header/loading mark; needs full-colour path |
| `apps/desktop/src/native_login.rs` | 1223 | `Icon::Serein` | `Icon::Melon` | Native login card mark |
| `crates/ui/src/icons.rs` | 1, 81, 200, 318 | doc comment, enum `Serein`, list entry, atlas key `serein-mark` | `Melon`, `melon-mark` | Atlas key must match regenerated `index.tsv` |
| `crates/ui/src/design.rs` | 1, 4, 107 | theme docs and label `Serein` | `Melon` | Single-word theme name; storage key stays `standard` |
| `crates/ui/src/settings.rs` | 711 | `format!("Serein {}", version)` | `Melon Discord {version}` | Settings footer |
| `crates/ui/src/updates.rs` | 302 | `**Serein Version:**` | `**Melon Discord Version:**` | Copyable diagnostics block |
| `crates/ui/src/updates.rs` | 333 | `Icon::Serein` | `Icon::Melon` | Update row |
| `crates/ui/src/updates.rs` | 394 | `format!("Serein {}", version)` | `Melon Discord {version}` | Updates page heading |
| `crates/ui/src/updates.rs` | 702 | `format!("Serein {}", entry.version)` | Leave as `Serein {version}` | These are **upstream release titles**; only relevant if the updater survives |
| `crates/ui/src/keybinds.rs` | 63 | `"Move around Serein…"` | `"Move around Melon Discord…"` | Keybind section description |
| `crates/ui/src/voice.rs` | 5048 | `"Serein call failed\nReason:…"` | `"Melon Discord call failed…"` | Copied failure text |
| `crates/platform/src/save.rs` | 10–11 | “Import Serein extension”, “Serein extensions” | “Import Melon Discord extension”, “Melon Discord extensions” | Keep `.serein-extension` filter value |
| `crates/platform/src/save.rs` | 72–74 | “Export Serein theme”, “Serein theme” | “Export Melon Discord theme”, “Melon Discord theme” | Keep `.serein-extension` filter value |
| `crates/platform/src/tray/macos.rs` | 11–13 | asset `serein-tray.png`; “Serein's own mark” | `melon-tray.png`; “Melon's own mark” | Menu-bar template image |
| `crates/platform/src/tray/macos.rs` | 122, 124 | title/tooltip `Serein` | `Melon Discord` | Menu-bar fallback and tooltip |
| `crates/platform/src/notifications.rs` | 57 | `System notifications are off in Serein settings.` | `…in Melon Discord settings.` | Notifications settings status |
| `crates/platform/src/notifications.rs` | 67 | `Run the packaged Serein.app…` | `Run the packaged Melon Discord.app…` | macOS unavailable message |
| `crates/platform/src/notifications.rs` | 196 | `title: "Serein"` | `title: "Melon Discord"` | Generic alert title |
| `crates/platform/src/notifications.rs` | 413, 469, 521, 546, 561, 577 | AUMID, `Serein.lnk`, toast id, appname, desktop-entry hint, history id | `shop.melondev.melondiscord` / `Melon Discord.lnk` / `Melon Discord` | Windows and Linux identity; 196 is the user-visible title |
| `crates/platform/src/startup.rs` | 49, 56, 86 | Windows Run value `Serein`; mismatch/path errors | `Melon Discord` | Windows startup only |
| `crates/platform/src/single_instance.rs` | 14, 19 | `cz.viceverse.serein` / `.development` | `shop.melondev.melondiscord` / `.development` | Windows event and Linux socket; macOS uses LaunchServices |
| `crates/platform/src/lib.rs` | 50 | `const SERVICE = "cz.viceverse.serein"` | `shop.melondev.melondiscord` | Keychain service **and** GTK app id |
| `crates/platform/src/startup/macos.rs` | 10 | `LABEL = "cz.viceverse.serein.startup"` | `shop.melondev.melondiscord.startup` | Distinct LaunchAgent |
| `crates/platform/src/startup/macos.rs` | 16 | `The Serein login entry…` | `The Melon Discord login entry…` | Startup error |
| `crates/local-store/src/lib.rs` | 335–343 | `serein-development`, `serein` | `melon-discord-development`, `melon-discord` | Required for coexistence |
| `crates/local-store/src/lib.rs` | 366 | `SEREIN_DATA_DIR` | `MELON_DISCORD_DATA_DIR` | Do not read the old value |
| `crates/diagnostics/src/lib.rs` | 37–38 | `serein.log`, `serein.1.log` | `melon-discord.log`, `melon-discord.1.log` | Log rotation names |
| `crates/diagnostics/src/lib.rs` | 204 | `serein-logs` | `melon-discord-logs` | Temp fallback |
| `crates/model/src/graphics.rs` | 29 | `Let Serein choose the GPU…` | `Let Melon Discord choose the GPU…` | GPU picker description |
| `crates/client-core/src/auth.rs` | 61, 73 | “Discord asked… Serein…” / “response Serein cannot read” | `Melon Discord` | Sign-in errors |
| `crates/discord-api/src/login.rs` | 68, 81, 85 | “Serein cannot show”, “Serein's network route”, “Serein does not understand” | `Melon Discord` | Sign-in errors |
| `crates/discord-gateway/src/remote_auth.rs` | 88 | “QR sign-in message Serein does not understand” | `Melon Discord` | QR auth error |
| `crates/discord-voice/src/audio/permission_macos.rs` | 13 | `Allow Serein…` | `Allow Melon Discord…` | Microphone denied message |
| `crates/discord-voice/src/camera.rs` | 528 | `Allow Serein…` | `Allow Melon Discord…` | Camera denied message |
| `crates/platform/src/hotkeys.rs` | 11–21 | “while Serein is focused”, “Allow Serein…” | `Melon Discord` | Global keybind status |
| `crates/platform/src/hotkeys.rs` | 704–708 | `Serein push to talk`, `Serein voice shortcut`, … | `Melon Discord …` | Global shortcut names shown by the OS |
| `crates/platform/src/captcha.js` | 29 | `Verified. Returning to Serein…` | `…to Melon Discord…` | Visible in the verification webview |
| `crates/platform/src/session.rs` | 31 | `…logout may wait for Serein.` | `…for Melon Discord.` | Terminal warning |
| `crates/platform/src/tray.rs` | 117–142, 360, 454–457 | `Show/Minimize/Restart/Quit Serein`, tooltip, voice states | `Melon Discord` | Windows tray only; deferred with Windows packaging |
| `crates/platform/src/tray/linux.rs` | 62, 192, 270, 276, 307–310 | `serein-tray.png`, `serein-symbolic`, title `Serein` | `melon-*`, `melon-discord-symbolic`, `Melon Discord` | Linux tray only |
| `crates/platform/src/login_linux.rs` | 271 | `Discord sign-in · Serein` | `Discord sign-in · Melon Discord` | Linux webview title |
| `crates/platform/src/captcha_linux.rs` | 194 | `Verification · Serein` | `Verification · Melon Discord` | Linux webview title |
| `crates/platform/src/lib.rs` | 218 | `Serein Flatpak login/verification…` | `Melon Discord Flatpak…` | Linux/Flatpak only |
| `apps/desktop/src/audio.rs` | 214–215 | `Audio worker stopped; restart Serein` | `…restart Melon Discord` | Voice status/error |
| `apps/desktop/src/video.rs` | 286 | `Video worker stopped; restart Serein` | `…restart Melon Discord` | Video status/error |

### 4.2 Font family names (phase 2)

These are visible in Settings → Appearance → fonts and are persisted by name.

| File | Line | Current | Proposed | Risk |
|---|---:|---|---|---|
| `crates/ui/src/fonts.rs` | 7–9 | `Serein Custom`, `Serein Custom Medium`, `Serein Custom SemiBold` | `Melon Custom`, … | Existing saved font choice breaks unless a legacy alias is mapped |
| `crates/ui/src/fonts.rs` | 438–503 | `Serein Name Bangers` … `Serein Name Kalam` | `Melon Name …` | Same; the `starts_with("Serein Name ")` check at line 925 and the assertions at 1458, 1467, 1489 and 1492 must move too |
| `apps/desktop/src/font_import.rs` | 173, 176, 182, 193, 231 | `Serein Custom` | `Melon Custom` | Mirrors the font module |

Recommendation: do these last, with a compatibility alias for the old family names. They are not
part of the core chrome and can be left unchanged for a first personal build.

### 4.3 Brand assets and icon-atlas generation

| File | Line | Current | Proposed | Risk / notes |
|---|---:|---|---|---|
| `assets/brand/serein-mark.svg` | — | white chat-wave silhouette | replace with `assets/brand/melon-mark.svg` (colour) and `melon-mark-mono.svg` (white silhouette) | Affects UI atlas and tray |
| `assets/brand/serein-1024.png` | — | current 1024 preview | replace with the delivered full-bleed/rounded icon | Not currently referenced by code |
| `assets/brand/serein-tray.png` | — | 72×72 black template | `melon-tray.png` 72×72, same treatment | macOS/Linux menu bar |
| `assets/brand/serein.svg`, `serein-flat.svg` | — | old gradient plate/lockup | replace with Melon lockup/flat variants or delete after references move | Brand README references them |
| `assets/brand/README.md` | 1–19 | describes Serein chat-wave and files | rewrite for Melon mark, palette, regeneration | Documentation |
| `tools/generate-icons.py` | 27 | `BRAND_MARK = "repo:assets/brand/serein-mark.svg"` | `…melon-mark-mono.svg` | Must be the white silhouette; the generator forces `fill="#fff"` but inner polygon fills override it |
| `tools/generate-icons.py` | 89 | `("serein-mark", BRAND_MARK, "131359…")` | `("melon-mark", …)` with the new SHA-256 | Hash check fails if the file changes |
| `assets/icons/index.tsv` | 59 | `serein-mark\t58` | `melon-mark\t58` | Regenerated by the tool |
| `assets/icons/README.md` | 62–63 | describes “Serein chat-wave” | describes the Melon mark | Documentation |
| `assets/icons/atlas.png` | — | 512×320 atlas | regenerate | Contains the old silhouette |
| `crates/ui/src/icons.rs` | 318 | `Icon::Serein => "serein-mark"` | `Icon::Melon => "melon-mark"` | Keep the same cell index |
| `crates/ui/src/notifications.rs` | 350 | `Icon::Serein` | `Icon::Melon` | Notification settings mark |
| `apps/desktop/src/main.rs` | 7328 | `Icon::Serein` | `Icon::Melon` | Header mark |
| `packaging/macos/Serein.icns` | — | old icon | `MelonDiscord.icns` | Build from the rounded 1024 PNG |
| `packaging/macos/Serein.icon/` | — | Icon Composer package | `MelonDiscord.icon` or remove the `actool` step | Current package has wave artwork; simplest is to drop it and ship ICNS |
| `packaging/macos/compile-icon.sh` | 10 | `--app-icon Serein` | `--app-icon MelonDiscord` | Also the `cp Serein.icns` line |
| `packaging/windows/Serein.ico` | — | old icon | `MelonDiscord.ico` | Deferred if not building Windows |
| `packaging/windows/serein.png` | — | window icon | `melon-discord.png` | Deferred |
| `packaging/windows/serein.rc` | 1 | `ICON "Serein.ico"` | `ICON "MelonDiscord.ico"` | Deferred |
| `packaging/linux/hicolor/**/serein.png` | — | old icon sizes | `melon-discord.png` | Deferred |
| `packaging/linux/hicolor/scalable/apps/serein.svg` | — | old scalable icon | `melon-discord.svg` | Deferred |
| `packaging/linux/hicolor/scalable/apps/serein-symbolic.svg` | — | old symbolic icon | `melon-discord-symbolic.svg` | Deferred |

**Important icon-integration detail:** `Icon::Serein` is consumed by `icons::paint(... color)`,
which multiplies the atlas pixels by the requested colour. The current `serein-mark.svg` is a
white silhouette, so that works. The canonical Melon mark is full-colour; feeding it into the
tinted atlas would darken it and lose the face. Use:

1. `melon-mark-mono.svg` for the atlas, tray and any one-colour context.
2. A separate RGBA texture from `melon-mark.svg` (or a 256 px PNG) for the sign-in header,
   loading screen and About surfaces, painted without a tint.
3. Change `app_mark()` in `apps/desktop/src/sign_in.rs` from “white mark on accent tile” to either
   the full-colour mark on a neutral tile, or keep the tile and use the white silhouette. Do not
   put the colour mark on the blue accent tile.

### 4.4 Packaging, bundle and updater

#### macOS (required)

| File | Line | Current | Proposed | Risk / notes |
|---|---:|---|---|---|
| `tools/xtask/src/main.rs` | 264 | `serein-{version}-setup.exe` | `melon-discord-{version}-setup.exe` | Windows only; deferred |
| `tools/xtask/src/main.rs` | 296 | `-p serein` | `-p melon-discord` | Only if the Cargo package is renamed |
| `tools/xtask/src/main.rs` | 303–308 | `serein.exe` / `serein` / `Serein.app/Contents` | `melon-discord.exe` / `melon-discord` / `Melon Discord.app/Contents` | Required for a clean bundle |
| `tools/xtask/src/main.rs` | 350 | `Serein.app/Contents/Resources` | `Melon Discord.app/Contents/Resources` | Same |
| `tools/xtask/src/main.rs` | 452 | `root.join("Serein.app")` | `root.join("Melon Discord.app")` | Signing path |
| `tools/xtask/src/main.rs` | 458 | `SEREIN_SIGNING_IDENTITY` | `MELON_SIGNING_IDENTITY` (optional) | Internal build env; can stay |
| `tools/xtask/src/main.rs` | 532 | `check -p serein` | `check -p melon-discord` | Only if the package is renamed |
| `apps/desktop/build.rs` | 17 | `-Wl,-rustc-link-arg-bin=serein=…` | `…-bin=melon-discord=…` | Must match the binary name or `cargo run` loses its plist |
| `apps/desktop/build.rs` | 25, 40, 46 | `Serein.ico`, `serein.res`, `serein.rc` | `MelonDiscord.ico`, `melon-discord.res`, `melon-discord.rc` | Windows only |
| `apps/desktop/Cargo.toml` | 2 | `name = "serein"` | `name = "melon-discord"` | Phase 2; changes all `-p` commands and the artifact name |
| `Cargo.lock` | package entry | `name = "serein"` | regenerated | Do not hand-edit |
| `packaging/macos/sign-release.sh` | 65, 70 | keychain profile `serein-release` | `melon-release` (optional) | Internal notarisation profile |
| `Casks/serein.rb` | 1–18 | frozen upstream cask | **Do not edit** | See §5; create a new cask only if distributing |

The workspace root `Cargo.toml` has no package name, description or repository metadata; the only
package identity is `apps/desktop/Cargo.toml:2`. `Cargo.lock` follows automatically. There is no
DMG target in the repository. The release workflow (`release.yml:126–137`) signs and zips
the `.app`; if a DMG is added later, its volume name and background should use the rounded icon
and “Melon Discord”.

#### Other platforms (deferred unless those targets are built)

| File | Line | Current | Proposed | Risk / notes |
|---|---:|---|---|---|
| `packaging/linux/serein.desktop` | 2–6 | `Name=Serein`, `Exec=serein`, `Icon=serein`, `StartupWMClass=cz.viceverse.serein` | `Melon Discord`, `melon-discord`, `melon-discord`, `shop.melondev.melondiscord` | Desktop id becomes `shop.melondev.melondiscord.desktop` |
| `crates/platform/src/lib.rs` | 273 | `child.env("FLATPAK_ID", "cz.viceverse.serein")` | `shop.melondev.melondiscord` (or `SERVICE`) | Linux/Flatpak child process identity |
| `packaging/linux/package.py` | 50–55, 74, 137–170 | `serein` paths, `Package: serein`, desktop file `cz.viceverse.serein.desktop` | `melon-discord` paths/package, new desktop file | Many derived paths |
| `packaging/appimage/build.py` | 23–26, 49–55 | `serein-…AppImage`, `Serein.AppDir`, `cz.viceverse.serein.desktop` | `melon-discord-…`, `Melon Discord.AppDir`, new desktop id | Upstream zsync URL must change or be removed |
| `packaging/flatpak/cz.viceverse.serein.json` | 2–3 | `app-id`, `command`, `rename-icon` | `shop.melondev.melondiscord`, `melon-discord`, `melon-discord` | File rename too |
| `packaging/flatpak/cz.viceverse.serein.metainfo.xml` | 3–6, 9, 15 | old id/name/summary/developer | Melon values | Developer id can stay `cz.viceverse` only if truthful; otherwise use the owner |
| `packaging/flatpak/serein.flatpakref` | 2–7 | old name/title/Icon/Url | Melon values | Upstream repo URL must change or be removed |
| `packaging/windows/installer.nsi` | 16–20 | `PRODUCT_NAME`, `PRODUCT_PUBLISHER`, `APP_EXE`, `APP_ID` | `Melon Discord`, publisher, `melon-discord.exe`, new AUMID | Also install dir, uninstall key, shortcut |
| `packaging/windows/setup.ps1` | 13–25 | `$appName = 'Serein'`, process `serein` | `Melon Discord`, `melon-discord` | Process-name checks |
| `packaging/windows/install-notifications.ps1` | 1–2, 66 | Serein shortcut text | Melon Discord | AUMID shortcut |
| `packaging/windows/serein-portable.cmd` | 2–4 | `serein.exe` | `melon-discord.exe` | Portable launcher |
| `packaging/nix/package.nix` | 96, 173–215 | `pname`, `Serein.app`, `serein` paths | `melon-discord`, `Melon Discord.app` | Many derived paths |
| `packaging/repositories/build.py` | 138, 154, 167 | repo name/title/HTML `Serein` | Melon values | Upstream-signed repo; defer |
| `packaging/repositories/setup.sh` | 2, 123–266 | Serein install script text | Melon values | Upstream repo; defer |
| `packaging/aur/PKGBUILD` | 2–10, 153–162 | `serein-bin`, URLs, paths | `melon-discord-bin` or leave upstream | Defer |

#### Updater (must be decided first)

`apps/desktop/src/updater.rs:21` hardcodes
`https://api.github.com/repos/ViceVerse-cz/Serein/releases`; line 695 builds download URLs from
the same repository and line 699 names the release repository in an error. The installer then
requires all of the following:

- top-level `Serein.app` (`updater_install.rs:655`, `724`, `727`, `729`, `822`, `952`);
- executable `Serein.app/Contents/MacOS/serein` (`724`, `1066`, `1072`);
- signed identifier `cz.viceverse.serein` (`777`), plus the same Team ID as the installed app;
- Windows `serein.exe` and the `Serein` uninstall key (`1000`);
- user-facing errors that say “Restart Serein”, “Move Serein”, “another Serein instance”
  (`147–306`, `911`).

After the rename, the identity check fails closed — which is safe, but the Updates page then
advertises updates that cannot install. Worse, if someone “fixes” the path checks without
changing the release source, the updater would replace Melon Discord with upstream Serein.

**Recommendation:** disable in-app updates for the personal build before changing identity.
Either remove the update menu/status path, or return a fixed “Updates are managed manually in this
personal build” message. If the owner later wants updates, point `RELEASES` at their own release
repository, build assets named `Melon Discord.app`/`melon-discord.exe`, sign with their own
Developer ID, and update every path and identifier above. Do not keep the upstream endpoint.

### 4.5 Localisation catalogs

All 15 catalogs contain the name. The English values are the source of truth; the other catalogs
already inflect the proper noun (`Sereins`, `Sereinu`, `Sereinie`, `Sereina`, `Sereine`,
`Sereinem`, Korean particles, Japanese particles). **Do not mechanically replace the token** in
non-English files: rewrite each sentence so “Melon Discord” agrees grammatically.

- English catalog: `crates/ui/locales/en-US/main.ftl`, 57 affected values.
- Other catalogs: `cs`, `de`, `es`, `fr`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `tr`, `vi`,
  `zh-CN`, `zh-TW`; 54–59 affected lines each.
- Fluent message keys containing `serein` are internal identifiers, not visible text. Keep the
  keys stable to avoid touching every call site; only values need to change.
- `app-menu-github` is intentionally left as “Serein on GitHub” because it points at upstream
  source. Relabel to “Upstream Serein on GitHub” if the mixed name is confusing; do not point it
  at a repository that does not exist.
- `vi/main.ftl:1` is a translator comment (“Bản dịch tiếng Việt ứng dụng Serein”); optional.
- The `i18n` test formats every English message in every catalog and will catch missing or
  malformed entries.

| Message id | en-US line | Current en-US value | Proposed en-US value |
|---|---:|---|---|
| `language-description` | 6 | Choose Serein's language. Discord content is never translated. | Choose Melon Discord's language. Discord content is never translated. |
| `description-network` | 28 | Proxy and DPI bypass for Serein's own connections on this device. | Proxy and DPI bypass for Melon Discord's own connections on this device. |
| `description-registered-games` | 33 | Share what you play, and fix or add the games Serein detects. | Share what you play, and fix or add the games Melon Discord detects. |
| `description-keybinds` | 35 | Keyboard shortcuts for Serein. | Keyboard shortcuts for Melon Discord. |
| `description-storage` | 36 | What Serein keeps on this device. | What Melon Discord keeps on this device. |
| `description-updates` | 37 | Keep Serein up to date on this device. | Keep Melon Discord up to date on this device. |
| `general-open-at-startup` | 50 | Open Serein when your computer starts | Open Melon Discord when your computer starts |
| `general-open-at-startup-description` | 51 | Serein signs in and connects in the background. | Melon Discord signs in and connects in the background. |
| `general-hide-decorations-description` | 57 | For tiling window managers: remove every title bar and border, including Serein's own. Move, resize and close Serein with your window manager. | For tiling window managers: remove every title bar and border, including Melon Discord's own. Move, resize and close Melon Discord with your window manager. |
| `general-custom-title-bar-description` | 59 | Replace the system title bar with Serein's own GTK 4 style header bar. | Replace the system title bar with Melon Discord's own GTK 4 style header bar. |
| `general-hide-title-bar` | 60 | Hide Serein title bar | Hide Melon Discord title bar |
| `general-keep-menu-bar` | 63 | Keep Serein in the menu bar | Keep Melon Discord in the menu bar |
| `general-keep-system-tray` | 64 | Keep Serein in the system tray | Keep Melon Discord in the system tray |
| `general-menu-bar-description` | 65 | Closing the window keeps Serein in the menu bar. Quit from its menu to exit. | Closing the window keeps Melon Discord in the menu bar. Quit from its menu to exit. |
| `general-linux-tray-description` | 66 | Closing keeps Serein running. Use the tray to show, minimize or quit. | Closing keeps Melon Discord running. Use the tray to show, minimize or quit. |
| `general-windows-tray-description` | 67 | Closing the window keeps Serein in the notification area. Quit from its menu to exit. | Closing the window keeps Melon Discord in the notification area. Quit from its menu to exit. |
| `general-graphics-api-description` | 72 | Takes effect after restarting Serein. Uses Automatic if the selected API cannot draw this window. | Takes effect after restarting Melon Discord. Uses Automatic if the selected API cannot draw this window. |
| `general-gpu-restart` | 74 | Takes effect the next time Serein starts. | Takes effect the next time Melon Discord starts. |
| `general-steady-refresh-rate-description` | 77 | While Serein is the active window, draw at the display's refresh rate so variable refresh rate (VRR, G-SYNC, FreeSync) displays can hold one rate instead of flickering. Uses more power. | While Melon Discord is the active window, draw at the display's refresh rate so variable refresh rate (VRR, G-SYNC, FreeSync) displays can hold one rate instead of flickering. Uses more power. |
| `steady-refresh-prompt-body` | 79 | Serein only redraws when something changes, which can make a G-SYNC display flicker while Serein is the active window. Steady refresh rate avoids that by drawing at the display's refresh rate, and uses more power. Turn it on? | Melon Discord only redraws when something changes, which can make a G-SYNC display flicker while Melon Discord is the active window. Steady refresh rate avoids that by drawing at the display's refresh rate, and uses more power. Turn it on? |
| `gpu-automatic-description` | 86 | Let Serein choose the GPU that can draw this window. | Let Melon Discord choose the GPU that can draw this window. |
| `account-menu-custom-status-editor-serein-clears-it` | 236 | Serein clears it | Melon Discord clears it |
| `fonts-show-ttf-or-otf-up-to-32-mib-saved-on-this` | 1173 | Fonts installed on this device, up to 32 MiB. A copy is saved for Serein. Code keeps its monospace font. | Fonts installed on this device, up to 32 MiB. A copy is saved for Melon Discord. Code keeps its monospace font. |
| `keybinds-show-voice-use-voice-shortcuts-while-another-app-is-focused-when-off` | 1697 | Use voice shortcuts while another app is focused. When off, shortcuts only work while Serein is focused. | Use voice shortcuts while another app is focused. When off, shortcuts only work while Melon Discord is focused. |
| `main-restoring-screen-serein` | 1775 | Serein | Melon Discord |
| `main-sign-in-disclosures-about-serein` | 1783 | About Serein | About Melon Discord |
| `main-sign-in-header-welcome-to-serein` | 1797 | Welcome to Serein | Welcome to Melon Discord |
| `main-sign-in-screen-serein` | 1806 | Serein | Melon Discord |
| `screen-body-send-what-your-mac-plays-along-with-the-screen-serein` | 2448 | Send what your Mac plays along with the screen. Serein's own call audio is left out. | Send what your Mac plays along with the screen. Melon Discord's own call audio is left out. |
| `screen-body-share-sound-from-other-apps-even-when-sharing-one-window` | 2450 | Share sound from other apps, even when sharing one window. Serein's own audio is left out. | Share sound from other apps, even when sharing one window. Melon Discord's own audio is left out. |
| `screen-body-share-the-shared-apps-sound-or-other-apps-for-a-screen` | 2454 | Share the shared app's sound, or every other app's sound when sharing a screen. Serein's own audio is left out. | Share the shared app's sound, or every other app's sound when sharing a screen. Melon Discord's own audio is left out. |
| `settings-activity-hidden` | 3648 | Hidden. Serein will not detect this game. | Hidden. Melon Discord will not detect this game. |
| `settings-activity-choose-program` | 3670 | Choose a running program. Serein shows it as your game whenever it runs. | Choose a running program. Melon Discord shows it as your game whenever it runs. |
| `settings-appearance-settings-restart-serein-after-changing-this-themes-can-customize-effects-while` | 3692 | Restart Serein after changing this. Themes can customize effects while enabled. | Restart Melon Discord after changing this. Themes can customize effects while enabled. |
| `settings-storage-page-messages-and-drafts-are-cached-on-this-device-inside-bounded` | 3729 | Messages and drafts are cached on this device inside bounded, account-isolated files. Cache data is not encrypted by Serein; saved login tokens use the OS credential store. | Messages and drafts are cached on this device inside bounded, account-isolated files. Cache data is not encrypted by Melon Discord; saved login tokens use the OS credential store. |
| `settings-storage-page-serein-does-not-collect-telemetry-or-upload-diagnostics-discord-retains` | 3733 | Serein does not collect telemetry or upload diagnostics. Discord retains service-side data according to its own policies. | Melon Discord does not collect telemetry or upload diagnostics. Discord retains service-side data according to its own policies. |
| `updates-update-settings-download-updates-in-the-background-restart-when-you-are-ready` | 4193 | Download updates in the background. Restart when you are ready. Serein still checks at startup and periodically when this is off. | Download updates in the background. Restart when you are ready. Melon Discord still checks at startup and periodically when this is off. |
| `updates-update-settings-serein-was-installed-via-your-distribution-run-this-in-a` | 4219 | Serein was installed via your distribution. Run this in a terminal to update. | Melon Discord was installed via your distribution. Run this in a terminal to update. |
| `updates-update-settings-the-log-folder-could-not-be-written` | 4241 | The log folder could not be written. Check Serein's data folder and try again. | The log folder could not be written. Check Melon Discord's data folder and try again. |
| `verification-show-safer-in-the-official-discord-app` | 4309 | Completing this check in the official Discord app is safer. Discord may ask newer accounts to verify a phone number after a check solved in Serein. | Completing this check in the official Discord app is safer. Discord may ask newer accounts to verify a phone number after a check solved in Melon Discord. |
| `onboarding-field-unsupported` | 4743 | This server asks a question Serein can't show yet. Finish joining in the Discord app. | This server asks a question Melon Discord can't show yet. Finish joining in the Discord app. |
| `public-upload-privacy` | 4795 | Anyone with the link can open this file. It is uploaded unchanged, metadata included, outside Discord, and Serein cannot delete it later. | Anyone with the link can open this file. It is uploaded unchanged, metadata included, outside Discord, and Melon Discord cannot delete it later. |
| `app-menu-about` | 4950 | About Serein | About Melon Discord |
| `app-menu-hide` | 4958 | Hide Serein | Hide Melon Discord |
| `app-menu-quit` | 4964 | Quit Serein | Quit Melon Discord |
| `app-menu-github` | 5006 | Serein on GitHub | Serein on GitHub |
| `setup-window-body` | 5252 | Let your desktop show behind Serein's panels | Let your desktop show behind Melon Discord's panels |
| `setup-window-restart` | 5254 | Serein needs a restart before transparency turns on or off. Your choice is saved now. | Melon Discord needs a restart before transparency turns on or off. Your choice is saved now. |
| `setup-desktop-body` | 5256 | Whether Serein opens with your computer, its title bar and the tray | Whether Melon Discord opens with your computer, its title bar and the tray |
| `setup-notifications-body` | 5262 | What Serein does when a message arrives while you are elsewhere | What Melon Discord does when a message arrives while you are elsewhere |
| `native-login-token-detail` | 5375 | Paste a session token you already have, for example from another Serein install. | Paste a session token you already have, for example from another Melon Discord install. |
| `native-login-about-risk` | 5376 | Unofficial clients like Serein can put your Discord account at risk. | Unofficial clients like Melon Discord can put your Discord account at risk. |
| `network-mode-dpi-description` | 5400 | Split the TLS ClientHello and resolve names over HTTPS, inside Serein only. No drivers or admin rights needed. | Split the TLS ClientHello and resolve names over HTTPS, inside Melon Discord only. No drivers or admin rights needed. |
| `network-mode-warp-description` | 5402 | Use WARP's local proxy mode. Set WARP to proxy mode yourself; Serein never changes it. | Use WARP's local proxy mode. Set WARP to proxy mode yourself; Melon Discord never changes it. |
| `network-probe-failed` | 5413 | The check could not reach Discord on any route. Serein keeps the route it was using, or Direct if there was none. | The check could not reach Discord on any route. Melon Discord keeps the route it was using, or Direct if there was none. |
| `network-isolation-note` | 5442 | Only Serein's own connections use this route. Other apps and your system network settings are not changed. Voice and video media still use direct UDP. | Only Melon Discord's own connections use this route. Other apps and your system network settings are not changed. Voice and video media still use direct UDP. |
| `network-error-relay` | 5451 | Serein could not start its local proxy relay and keeps retrying. Discord requests fail until it starts; choose Direct to connect without it. | Melon Discord could not start its local proxy relay and keeps retrying. Discord requests fail until it starts; choose Direct to connect without it. |

### 4.6 README and docs

`README.md` is copied into the packaged app by `xtask`, so it is user-facing even though most of
it is upstream documentation. Recommended treatment:

| File | Line | Current | Proposed | Notes |
|---|---:|---|---|---|
| `README.md` | 1 | `# Serein` | `# Melon Discord` | Add a one-paragraph “personal build based on Serein” note directly below |
| `README.md` | 40 | `Serein communicates directly…` | `Melon Discord communicates directly…` | Keep the Discord ToS warning and upstream attribution |
| `README.md` | 110 | `Serein.app` | `Melon Discord.app` | Local Nix build path |
| `README.md` | 218 | AUMID `cz.viceverse.serein` | `shop.melondev.melondiscord` | Windows section; deferred |
| `README.md` | 252 | `Serein.app` | `Melon Discord.app` | macOS release instructions |
| `README.md` | 327–329 | `serein-development`, `SEREIN_DATA_DIR`, `serein` | `melon-discord-development`, `MELON_DISCORD_DATA_DIR`, `melon-discord` | Data-dir documentation must match code |

Do **not** mass-rename `docs/`. Those files document the upstream project, and many contain
historical evidence, issue links and benchmark filenames. If the personal build is published,
update only the current-behaviour claims later: `docs/storage-policy.md` (data dir), `docs/platform-support.md` (bundle id/notifications), `docs/design.md` (icon atlas name), and
`docs/authentication.md` (user-agent). Leave `docs/pr-evidence/**` and `docs/screenshots/perf-serein-*`
untouched; the filenames are referenced by README.

### 4.7 Outbound and internal identifiers (not chrome)

These do not appear in the interface, but they still contain the name. Rename them only as a
deliberate full purge; each has a persistence or compatibility cost.

| Area | Current | Proposed | Risk / notes |
|---|---|---|---|
| Outbound user agent | `Serein/{version}` in `apps/desktop/src/updater.rs:449`, `apps/desktop/src/audio/soundcloud.rs:26`, `crates/discord-api/src/upload/external.rs:63` | `MelonDiscord/{version}` | Server-visible identity; low risk, but update `docs/authentication.md` and any allowlists. Not required for macOS chrome |
| Diagnostic env vars | `SEREIN_VOICE_DIAGNOSTICS`, `SEREIN_FRAME_DIAGNOSTICS`, `SEREIN_MEMORY_DIAGNOSTICS`, `SEREIN_MEMBER_DIAGNOSTICS`, `SEREIN_GATEWAY_DIAGNOSTICS` | `MELON_*` | Existing scripts/docs break; optional |
| Build/release env vars | `SEREIN_CHANNEL`, `SEREIN_SIGNING_IDENTITY`, `SEREIN_RELEASE_TAG`, `SEREIN_REPO_BASE_URL` | `MELON_*` | CI/release only; optional |
| Persisted font keys | `serein-font-weights` (`crates/ui/src/design.rs:1067`), `serein-font-definitions` (`crates/ui/src/fonts.rs:11`) | `melon-*` | Resets saved font settings unless an old-key fallback is read |
| egui widget ids | `serein-round-corners` (`apps/desktop/src/main.rs:6187`, `round_corners.rs`), `serein-autoscroll` (`crates/ui/src/scroll.rs:210`), `serein-profile-opener` (`crates/ui/src/profiles.rs:3099`) | `melon-*` | Mostly transient; low value |
| Windows window properties | `Serein.CustomCaption.*` (`crates/platform/src/window_effects/dwm.rs:21,23`), `Serein.TrayState`, `Serein.TrayCallback` | `Melon.*` | Internal Win32 properties; optional |
| KWin workspace | `special:serein-tray` (`crates/platform/src/compositor.rs:43`), `serein-tray-{pid}` (`compositor/kwin.rs:124`) | `special:melon-tray`, `melon-tray-{pid}` | Linux only; must update both sides together |
| Thread names | `serein-instance`, `serein-notifications`, `serein-log`, `serein-gsync`, `serein-frame-sample` | `melon-*` | Debugger/profiler labels only |
| Objective-C classes/selectors | `SereinMenuTarget`, `SereinTrayTarget`, `sereinCommand:`, `showSerein:` | leave | Internal runtime symbols; renaming is churn with no user-visible benefit |

---

## 5. Must NOT be renamed

These are upstream attribution, functional boundaries, or documentation of the upstream project.
Renaming them would break compatibility, licences or provenance.

| File / area | Exact reference | Why it stays |
|---|---|---|
| `LICENSE-MIT` | line 3: `Copyright (c) 2026 Serein contributors` | MIT requires preserving the copyright notice |
| `LICENSE-APACHE` | whole file | No “Serein” string, but it is the upstream licence; keep intact |
| `THIRD_PARTY_NOTICES.md` | lines 4, 75, 87, 110, 114, 118, 123, 131, 136, 157, 171, 173, 183, 193, 218, 343 | Third-party licences and provenance; must ship unchanged |
| `vendor/**/SEREIN-PATCH.md` | `vendor/davey`, `vendor/egui`, `vendor/gpu-allocator`, `vendor/hpke-rs`, `vendor/smithay-clipboard`, `vendor/wry` | Patch provenance for upstream source |
| `vendor/egui/patches/0006-Serein-…` etc. | patch filenames | Upstream patch identifiers; renaming breaks provenance/links |
| `vendor/hpke-rs/src/serein_sha3.rs` | module name | Vendored code symbol; not user-facing |
| `Casks/serein.rb` | whole file | Frozen upstream cask that points at `ViceVerse-cz/homebrew-serein`; editing it would misdirect users |
| `.github/**` | workflows, release scripts, issue templates | Upstream project automation and repository links |
| `.agents/skills/serein-*` | skill names, scripts, references | Internal project guide; not user-facing |
| `AGENTS.md`, `CONTRIBUTING.md` | “Serein” references | Repository process documentation (`SECURITY.md` has no Serein string) |
| `docs/**` | including `docs/pr-evidence/**`, `docs/screenshots/perf-serein-*` | Upstream documentation and historical evidence |
| `README.md` upstream install/download sections | `ViceVerse-cz/Serein` URLs, badges, taps, Flatpak/Nix/AUR commands | Attribution and accurate upstream distribution instructions |
| Extension file format | `.serein-extension` in `examples/`, `extensions/`, `packaging/linux/package.py`, `crates/platform/src/save.rs` | On-disk compatibility; changing it breaks existing packages |
| Extension SDK | crate `serein-extension-sdk`, ABI exports `serein_alloc`, `serein_invoke` (`crates/extensions/src/runtime.rs:33–34, 115`) | Public ABI; renaming breaks every extension |
| Capability globals | `__SEREIN_LOGIN_CAPABILITY__`, `__SEREIN_CAPTCHA_CONFIG__`, `window.sereinCaptchaLoaded`, `sereinLogin` | Webview-to-native protocol; internal boundary |
| Custom emoji fixtures | `serein_wave`, `serein_party` in tests/mentions/emoji picker | Synthetic fixture data, not the product name |
| Upstream URLs | `github.com/ViceVerse-cz/Serein`, releases API, raw catalog, issue links, homepage | Source attribution; must remain accurate |
| `packaging/aur`, `packaging/repositories`, `packaging/flatpak/serein.flatpakref` | upstream package names and signed repo URLs | They describe upstream distribution, not this personal build. Leave them until the target is actually built, then rename as one scoped task (§4.4) |
| `melonclienttr/extracted/assets/gnix-client/*` | GNIX blue “G” icon | Different brand; not used for Melon |
| Test fixtures/authors | `"Serein contributors"` in `crates/extensions/**`, `apps/desktop/src/extension_bridge.rs`, demo fixtures | Attribution/fixture metadata, not chrome |
| `docs/screenshots/perf-serein-*.png` | filenames | Referenced by README benchmarks |

---

## 6. Ordered implementation change list

Do these in order. Each phase should leave the app buildable.

### Phase 0 — Baseline and safety

1. Confirm `git status --short`; preserve the existing modified `apps/desktop/src/native_login.rs`
   and `apps/desktop/src/sign_in.rs`. Do not stash or revert them.
2. Run the baseline check (`cargo xtask check`, or the smallest useful build for the machine) and
   record any pre-existing failures.
3. Back up `~/Library/Application Support/serein` if local history matters. Do not copy the
   keychain item; plan to sign in again.
4. **Disable or repoint the in-app updater before changing the bundle id** so it cannot install
   an upstream Serein build over the new app. This is the highest-risk item.

### Phase 1 — Brand assets

5. Add `assets/brand/melon-mark.svg` from
   `/Users/jass/melondev.shop/brand/melon-mark.svg`.
6. Add `assets/brand/melon-mark-mono.svg` — the same polygons with `fill="#fff"` — for the tinted
   atlas and tray template.
7. Add `assets/brand/melon-tray.png` (72×72 black-on-transparent), and a full-colour 256 px PNG
   for the UI mark.
8. Update `assets/brand/README.md`; replace the old `serein-*` brand files only after every
   reference has moved.
9. Update `tools/generate-icons.py` (`BRAND_MARK`, icon name, SHA-256) and regenerate
   `assets/icons/atlas.png` + `index.tsv`. Update `assets/icons/README.md`.
10. Update `crates/ui/src/icons.rs`: enum `Serein` → `Melon`, atlas key, `Icon::ALL`; update the
    five `Icon::Serein` call sites plus the enum/list/match definitions. Add a non-tinted colour
    texture path for the sign-in/loading mark; do not paint the colour mark through
    `icons::paint` with an accent colour.
11. Build `MelonDiscord.icns` from `melon-icon-rounded-1024.png` with `sips` + `iconutil`.
    Update `packaging/macos/compile-icon.sh`; either create a matching `MelonDiscord.icon`
    package or remove the `actool` step and ship the ICNS. Update `CFBundleIconFile`/
    `CFBundleIconName`.

### Phase 2 — Core identity (before strings, so the two apps separate cleanly)

12. Change `CFBundleIdentifier` to `shop.melondev.melondiscord`; `CFBundleName`/
    `CFBundleDisplayName` to `Melon Discord`; add `NSHumanReadableCopyright`.
13. Change `crates/platform/src/lib.rs` `SERVICE` to `shop.melondev.melondiscord` (keychain and
    GTK app id).
14. Change `crates/local-store` data directories to `melon-discord`/`melon-discord-development`
    and the env override to `MELON_DISCORD_DATA_DIR`.
15. Change log files/fallback folder, diagnostics filename, single-instance names, macOS startup
    label, Windows Run value, Windows AUMID/shortcut, Linux desktop id.
16. Change the window title and `with_app_id` in `apps/desktop/src/main.rs`.
17. Decide the binary question:
    - **Recommended:** rename Cargo package/binary to `melon-discord`, app to
      `Melon Discord.app`; update `xtask`, `build.rs`, Info.plist and updater paths.
    - **Lower risk:** keep the crate/binary `serein` for now, change only display/bundle ids.
      Activity Monitor and `pgrep` still show `serein`, so this is not a complete rename.
18. Rebuild and confirm the new app launches beside the old one with separate data. Sign in
    once. Check that the old Serein still launches and its data is untouched.

### Phase 3 — English chrome and user-visible errors

19. Apply the 57 en-US value changes in §4.5 (keep keys stable; leave `app-menu-github` as
    upstream attribution).
20. Apply the hardcoded chrome/error strings in §4.1 (notifications, tray, file dialogs, voice,
    camera, hotkeys, auth errors, diagnostics, theme label, version labels).
21. Update assertions and dev tools that pin the old name: `tools/tray-debug/src/main.rs:129`,
    `crates/platform/src/notifications.rs:675`, the tray tests in `crates/platform/src/tray.rs`,
    the font tests at `crates/ui/src/fonts.rs:1458–1492`, and the packaging tests under
    `packaging/{windows,flatpak,repositories}`. These are not chrome, but they will fail CI if
    left behind.
22. Leave the updater release-title strings alone if the updater is disabled; otherwise revisit
    §4.4 first.

### Phase 4 — Localisation

23. Rewrite the same values in all 14 non-English catalogs, respecting inflection and particles.
    Do not run a blind token replacement.
24. Run the i18n test that formats every English message in every catalog. Fix missing keys or
    syntax errors.

### Phase 5 — Packaging and docs

25. Update `packaging/macos/Info.plist`, `compile-icon.sh`, `xtask`, and `build.rs` for the new
    bundle/app/icon paths.
26. Update `README.md` title, local build paths, data-dir text and AUMID references; keep the
    upstream install/download sections and attribution.
27. Leave all other package targets (Linux/Windows/Flatpak/Nix/AUR/repositories) alone unless
    they will actually be built. If they will, apply §4.4’s deferred table as one separate task.

### Phase 6 — Verification

28. Build the app bundle and run it from `/Applications` (not `cargo run`) so LaunchServices,
    TCC, notifications and the Dock use the real bundle.
29. Verify:
    - Dock/app switcher icon and About panel show Melon Discord and the melon artwork.
    - Window title and app menu say Melon Discord; menu-bar item uses the melon template and is
      legible in light/dark menu bars.
    - Sign-in/loading screen shows the Melon mark without a blue tint washing out the colours.
    - Notification permission prompt and a test notification show “Melon Discord”.
    - Settings version footer, theme picker, file import/export dialogs and keybind errors use the
      new name.
    - Data is created under `~/Library/Application Support/melon-discord`; the old `serein`
      directory is untouched.
    - Launching Melon Discord does not focus Serein; toggling startup for one does not change the
      other; a second Melon launch focuses the first.
    - Microphone/camera/screen-recording prompts show the new name; denied-state messages say
      Melon Discord.
    - `codesign -d --verbose=4 "Melon Discord.app"` shows the new identifier; `plutil -p` shows
      the new Info.plist values.
    - `cargo xtask check` passes; `git diff` contains no accidental upstream attribution changes.

---

## 7. Verification status of this audit

- **Observed:** all branding paths, MD5s, SVG structure, source line numbers and grep counts in
  this document were read from the files on disk on 2026-12-04.
- **Observed:** both delivered PNGs are 1024×1024, RGBA, non-blank, with the alpha counts and
  hashes in §2.3; both were opened and inspected.
- **Observed:** `rsvg-convert`, ImageMagick and Inkscape are absent; `qlmanage` flattens alpha;
  Pillow 13.0.0 is present and was used.
- **Not verified:** the proposed renames have not been applied, so no build, launch, TCC prompt,
  notification, keychain access or notification-permission test has been run. §6 is a plan, not
  evidence of a working rename.
- **Not verified:** the 14 non-English translations have not been rewritten or reviewed by native
  speakers. The en-US table is authored; the other catalogs need grammatical review.
- **Line-number caveat:** the working tree had unrelated uncommitted debug edits in
  `apps/desktop/src/main.rs`, `apps/desktop/src/native_login.rs`, `apps/desktop/src/sign_in.rs`,
  `crates/discord-api/src/login.rs`, `crates/discord-gateway/src/remote_auth.rs` and
  `crates/platform/src/lib.rs` while this audit ran. The numbers above were re-checked against
  that tree, but re-run `grep -n` immediately before editing; another session can shift them.

---

## Appendix A — exact locale line map

Every line containing “serein” (case-insensitive) in each catalog:

| Locale file | Hits | Line numbers |
|---|---:|---|
| `crates/ui/locales/cs/main.ftl` | 57 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1134, 1658, 1736, 1744, 1758, 1767, 2397, 2399, 2403, 3599, 3621, 3643, 3680, 3684, 4146, 4172, 4194, 4262, 4687, 4739, 4895, 4903, 4909, 4951, 5190, 5192, 5194, 5200, 5311, 5312, 5336, 5338, 5349, 5378, 5387 |
| `crates/ui/locales/de/main.ftl` | 56 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1648, 1726, 1734, 1748, 1757, 2387, 2389, 2393, 3587, 3609, 3631, 3668, 3672, 4132, 4158, 4180, 4248, 4681, 4731, 4885, 4893, 4899, 4941, 5183, 5185, 5187, 5193, 5302, 5303, 5327, 5329, 5340, 5369, 5378 |
| `crates/ui/locales/en-US/main.ftl` | 57 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1173, 1697, 1775, 1783, 1797, 1806, 2448, 2450, 2454, 3648, 3670, 3692, 3729, 3733, 4193, 4219, 4241, 4309, 4743, 4795, 4950, 4958, 4964, 5006, 5252, 5254, 5256, 5262, 5375, 5376, 5400, 5402, 5413, 5442, 5451 |
| `crates/ui/locales/es/main.ftl` | 56 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1648, 1726, 1734, 1748, 1757, 2387, 2389, 2393, 3587, 3609, 3631, 3668, 3672, 4132, 4158, 4180, 4248, 4681, 4733, 4888, 4896, 4902, 4944, 5186, 5188, 5190, 5196, 5305, 5306, 5330, 5332, 5343, 5372, 5381 |
| `crates/ui/locales/fr/main.ftl` | 56 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1648, 1726, 1734, 1748, 1757, 2387, 2389, 2393, 3587, 3609, 3631, 3668, 3672, 4132, 4158, 4180, 4248, 4681, 4731, 4885, 4893, 4899, 4941, 5183, 5185, 5187, 5193, 5302, 5303, 5327, 5329, 5340, 5369, 5378 |
| `crates/ui/locales/it/main.ftl` | 56 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1648, 1726, 1734, 1748, 1757, 2387, 2389, 2393, 3587, 3609, 3631, 3668, 3672, 4132, 4158, 4180, 4248, 4681, 4731, 4885, 4893, 4899, 4941, 5183, 5185, 5187, 5193, 5302, 5303, 5327, 5329, 5340, 5369, 5378 |
| `crates/ui/locales/ja/main.ftl` | 54 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 62, 63, 64, 65, 66, 70, 73, 75, 82, 233, 1582, 1660, 1668, 1682, 1691, 2317, 2319, 2323, 3482, 3504, 3526, 3563, 3567, 4019, 4045, 4067, 4135, 4522, 4670, 4678, 4684, 4726, 4999, 5001, 5012, 5041, 5050, 5064, 5231, 5289, 5291, 5378, 5379 |
| `crates/ui/locales/ko/main.ftl` | 55 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1095, 1619, 1697, 1705, 1719, 1728, 2362, 2364, 2368, 3545, 3567, 3589, 3626, 3630, 4108, 4130, 4198, 4614, 4666, 4817, 4825, 4831, 4873, 5112, 5114, 5122, 5323, 5324, 5348, 5350, 5361, 5390, 5399 |
| `crates/ui/locales/pl/main.ftl` | 57 | 6, 28, 35, 36, 37, 50, 51, 57, 59, 60, 62, 63, 64, 65, 66, 70, 73, 75, 82, 232, 1066, 1584, 1662, 1670, 1684, 1693, 2316, 2318, 2322, 3479, 3501, 3523, 3560, 3564, 4027, 4053, 4075, 4143, 4538, 4686, 4694, 4700, 4742, 5022, 5024, 5035, 5064, 5073, 5076, 5220, 5284, 5286, 5287, 5288, 5294, 5373, 5374 |
| `crates/ui/locales/pt-BR/main.ftl` | 56 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1648, 1726, 1734, 1748, 1757, 2387, 2389, 2393, 3587, 3609, 3631, 3668, 3672, 4132, 4158, 4180, 4248, 4681, 4731, 4885, 4893, 4899, 4941, 5183, 5185, 5187, 5193, 5302, 5303, 5327, 5329, 5340, 5369, 5378 |
| `crates/ui/locales/ru/main.ftl` | 57 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 237, 1149, 1673, 1751, 1759, 1773, 1782, 2415, 2417, 2421, 3615, 3637, 3659, 3696, 3700, 4164, 4190, 4212, 4280, 4708, 4758, 4914, 4922, 4928, 4970, 5209, 5211, 5213, 5219, 5328, 5329, 5353, 5355, 5366, 5395, 5404 |
| `crates/ui/locales/tr/main.ftl` | 56 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 237, 1649, 1727, 1735, 1749, 1758, 2388, 2390, 2394, 3588, 3610, 3632, 3669, 3673, 4126, 4152, 4174, 4242, 4667, 4719, 4874, 4882, 4888, 4930, 5169, 5171, 5173, 5179, 5288, 5289, 5313, 5315, 5326, 5355, 5364 |
| `crates/ui/locales/vi/main.ftl` | 59 | 1, 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1173, 1697, 1775, 1785, 1789, 1803, 1812, 2454, 2456, 2460, 3640, 3662, 3690, 3727, 3731, 4191, 4217, 4239, 4307, 4731, 4783, 4938, 4946, 4952, 4994, 5236, 5238, 5240, 5246, 5359, 5360, 5384, 5386, 5397, 5426, 5435 |
| `crates/ui/locales/zh-CN/main.ftl` | 57 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1131, 1655, 1733, 1741, 1755, 1764, 2409, 2411, 2415, 3609, 3631, 3653, 3693, 3697, 4155, 4181, 4203, 4271, 4692, 4744, 4901, 4909, 4915, 4957, 5196, 5198, 5200, 5206, 5315, 5316, 5340, 5342, 5353, 5382, 5391 |
| `crates/ui/locales/zh-TW/main.ftl` | 57 | 6, 28, 33, 35, 36, 37, 50, 51, 57, 59, 60, 63, 64, 65, 66, 67, 72, 74, 77, 79, 86, 236, 1131, 1655, 1733, 1741, 1755, 1764, 2409, 2411, 2415, 3609, 3631, 3653, 3693, 3697, 4155, 4181, 4203, 4271, 4692, 4744, 4901, 4909, 4915, 4957, 5196, 5198, 5200, 5206, 5315, 5316, 5340, 5342, 5353, 5382, 5391 |

## Appendix B — method and counts

Commands used:

```sh
grep -ril serein --exclude-dir=target --exclude-dir=.git --exclude-dir=melon .
grep -rnE 'cz\.viceverse\.serein|Serein\.app|serein\.exe|Serein\.lnk|Serein\.icns|Serein\.ico' .
grep -rn 'Serein' apps crates packaging tools assets Casks
grep -rho 'SEREIN_[A-Z0-9_]*' .
md5 /Users/jass/melondev.shop/brand/*.svg /Users/jass/melondev-main/brand/*.svg
sips -g pixelWidth -g pixelHeight -g hasAlpha docs/melon/branding/*.png
```

Pre-audit counts: 426 matching files; 57 en-US locale values; 15 locale catalogs; 198 hits for the
six hardcoded identity forms (`cz.viceverse.serein`, `Serein.app`, `serein.exe`, `Serein.lnk`,
`Serein.icns`, `Serein.ico`). The 198 includes documentation and upstream automation, which is
why §5 exists.

Repository constraints in `AGENTS.md` were respected: user-facing text belongs in Fluent keys in
all catalogs, so the implementation should change every catalog in the same change and run the
i18n test. The audit itself does not modify any application file.
