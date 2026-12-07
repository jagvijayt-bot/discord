# Melon Discord roadmap: 1.0.2 and 1.1.0

1.0.2 is the bug-fix release in progress (the items below this section). 1.1.0 is the next
major release.

## 1.1.0: Spotify island

- [ ] **Every island animation runs:** check which spring, morph, track-change and hover
      animations are gated off (`motion::Fx` checks in `crates/ui/src/spotify_island.rs`) and
      make them play whenever the Animations plugin is on.
- [ ] **Lyrics:** synced lyrics on screen, with a setting for where they show (in the island,
      under it at the top of the window, or off). Source: LRCLIB (free, no account). Off by
      default and opt-in, because it sends the track title and artist to a third party.
- [ ] **Vibe settings:** island style options (for example colours taken from the album art,
      compact or expanded by default, glass or solid).
- [ ] **Follows the app theme:** picking Melon, Eclipse or any other theme in Appearance must
      restyle the island too. Today `spotify_island.rs` has 50 hard-coded colours and never calls
      `design::palette`. Move them to palette tokens, then check other custom-painted surfaces
      for the same problem.

## 1.1.0: Video

- [ ] **Camera seen by others:** the camera works locally, but nobody has confirmed other people
      see it. The camera's video packets have the same gap that the 1.0.2 screen-share fix closes
      (no RTP header extensions), so give camera packets the extensions too (content type
      0 = camera), then test with an official client on the other side.
- [ ] **Screen share confirmed end to end:** test the 1.0.2 fix with an official client watching,
      using `SEREIN_VOICE_DIAGNOSTICS=1` if it still fails.

## 1.1.0: Animations

- [ ] **Animation polish pass:** audit every animation with the `unslop` skill and redo the ones
      that look generic (linear fades, uniform bounces, glows, pulsing). One motion language:
      the springs and timings in `crates/ui/src/motion.rs`, nothing ad hoc.
- [ ] **Open an image:** the picture grows from its thumbnail into the viewer and shrinks back
      on close.
- [ ] **Calls:** ringing (incoming and outgoing), connecting, someone joining or leaving, and
      disconnecting each get their own transition.
- [ ] **Screen share:** starting, stopping and opening someone's stream animate in and out.
- [ ] **Every animation stays toggleable:** add a **Calls & streams** category next to the six
      existing ones (Popups, Highlights, Messages, Reactions, Hover, Pages) in the Animations
      plugin, keep the speed slider, and respect Reduce Motion.

## 1.1.0: One Plugins page

- [ ] **Extensions and built-in plugins look like one list:** the Plugins page still shows
      built-in plugins and installed extension packages as two different designs. Use one card
      (name, description, author, switch, settings button) and one list with search and
      filters (All, Built-in, Installed, Enabled), so a user can't tell which kind is which
      unless they look at the label.

## Features

- [x] (Already in 1.0.0: Settings › Profile.) **Edit your own profile:** bio ("About me"), pronouns, display name, banner colour.
      Save from Settings › Profile and update the profile card at once.
- [x] (Already in 1.0.0.) **Remove roles from members** (in servers where you have Manage Roles):
      right-click a member › Roles shows every role with a check, as Discord does.
      Respect role hierarchy: roles at or above your highest role stay locked.
- [x] (Already in 1.0.0; decorations are opt-in in Settings.) **Profile picture area like Discord:** avatar with the status dot cut out of its edge,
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
- [x] (Fixed in 1.0.2.) Glass corner radius 12 vs 14 (`design::interactive_card_frame`); search highlight colour
      should use a palette token.
- [x] (Fixed in 1.0.2.) Popups that still use an opaque fill under Liquid Glass (`account_menu.rs`, `emoji_picker.rs`,
      `reactions.rs`) should use `design::glass_overlay_fill`.
- [x] (Fixed in 1.0.2, for results in the open channel.) Message "Apps" menu in search results (only the timeline and user menus have it).
