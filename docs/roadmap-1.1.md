# Melon Discord 1.0.2 roadmap

Planned as 1.1.0 and shipping as 1.0.2. In progress.

## Features

- [ ] **Edit your own profile:** bio ("About me"), pronouns, display name, banner colour.
      Save from Settings › Profile and update the profile card at once.
- [ ] **Remove roles from members** (in servers where you have Manage Roles):
      right-click a member › Roles shows every role with a check, as Discord does.
      Respect role hierarchy: roles at or above your highest role stay locked.
- [ ] **Profile picture area like Discord:** avatar with the status dot cut out of its edge,
      banner behind it, avatar overlapping the banner, avatar decorations and the
      "Edit Profile" button on your own card.

## Bugs

- [ ] **Screen share is not visible to others.** Starting a screen share looks fine locally,
      but other people in the call never see the stream. Check that video packets are really
      sent (encoder output, RTP/SSRC announcement on the voice gateway, DAVE encryption of
      video frames) and compare against a stream started from the official client.

- [x] **Settings sidebar overlaps itself.** Fixed in 1.0.1. In User Settings the new vertical pill tabs
      (`pill_tabs::vertical_pill_tabs`, wired in `crates/ui/src/settings.rs` around line 689)
      are painted over the old list instead of replacing it: section headers ("APP SETTINGS",
      "CUSTOMIZATION") land on top of rows, only the first row of each section gets a pill,
      and the rest (Profile, Privacy, Notifications, Voice & Video, Keybinds…) sit underneath.
      Log out and the version footer are drawn in the middle of the list. Fix the layout so each
      section allocates its own height, then check the friends, server settings, roles and
      emoji picker rails that use the same component.

## Known follow-ups from 1.0.0

- [ ] Translate the remaining English-only text: Custom RPC panel, voice stream buttons
      ("Watch Stream" and similar), theme editor errors, the file-size "bytes" unit, the Spotify island.
- [x] (Fixed in 1.0.1.) Network User-Agent still says `Serein/…` (`apps/desktop/src/audio/soundcloud.rs`,
      `crates/discord-api/src/upload/external.rs`).
- [ ] Glass corner radius 12 vs 14 (`design::interactive_card_frame`); search highlight colour
      should use a palette token.
- [ ] Popups that still use an opaque fill under Liquid Glass (`account_menu.rs`, `emoji_picker.rs`,
      `reactions.rs`) should use `design::glass_overlay_fill`.
- [ ] Message "Apps" menu in search results (only the timeline and user menus have it).
