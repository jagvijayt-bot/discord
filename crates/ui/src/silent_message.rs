//! The composer's quiet switch: a message that arrives without pushing anyone's notifications.
//! The marker it adds is the one the composer's `@silent` shortcut inserts, which the transport
//! strips before sending and turns into the message's suppressed-notifications flag.
use crate::{i18n::translate, icons};

/// The built-in plugin that offers the switch.
const PLUGIN: &str = "silent-message-toggle";
/// The marker plus one separator, exactly the shape the transport recognises at the very start.
/// It is also the prefix [`model::message_options::PREFIX_ALLOWANCE`] reserves room for.
const MARKER: &str = "@silent ";

/// Whether the next message goes out quietly, and whether that survives the send.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SilentState {
	/// The switch is on for the message being composed.
	pub active: bool,
	/// "Stay silent": the switch is still on after a message is sent.
	pub sticky: bool,
}

impl SilentState {
	/// The text to queue for `draft`, or `None` when the switch changes nothing: it is off,
	/// the draft already asks for quiet, or it has no words to send quietly.
	pub fn outgoing(&self, draft: &str) -> Option<String> {
		if !self.active || draft.trim().is_empty() || model::message_options::content(draft).1 {
			return None;
		}
		Some(format!("{MARKER}{draft}"))
	}

	/// A message was queued: a one-shot switch turns itself off, a sticky one stays on.
	pub fn sent(&mut self) {
		if !self.sticky {
			self.active = false;
		}
	}

	/// The tooltip that says what the bell does next, for the switch as it stands.
	fn tooltip(&self) -> &'static str {
		if self.sticky {
			"composer-silent-stay"
		} else if self.active {
			"composer-silent-on"
		} else {
			"composer-silent-off"
		}
	}
}

/// The bell that sits with the composer's other buttons: a click sends this message quietly, a
/// right-click keeps every message quiet until it is turned off again. Returns whether the
/// message being composed now sends quietly, so the caller can show it.
pub(crate) fn composer_bell_button(ui: &mut egui::Ui, state: &mut SilentState) -> bool {
	if !crate::built_in_plugins::on(ui.ctx(), PLUGIN) {
		// A switch left on when the plugin was turned off must not quiet the next send.
		*state = SilentState::default();
		return false;
	}
	let response = icons::toggle(
		ui,
		icons::Icon::Bell,
		28.0,
		state.active,
		&translate(state.tooltip()),
	);
	if response.secondary_clicked() {
		state.sticky = !state.sticky;
		// Staying silent starts now, not only after the next ordinary message.
		state.active |= state.sticky;
	}
	if response.clicked() {
		state.active = !state.active;
	}
	state.active
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::sync::Arc;

	fn ctx_with_plugin(on: bool) -> egui::Context {
		let ctx = egui::Context::default();
		let ids: std::collections::BTreeSet<String> = if on {
			[PLUGIN.to_owned()].into()
		} else {
			Default::default()
		};
		crate::built_in_plugins::publish(&ctx, &Arc::new(ids));
		ctx
	}

	#[test]
	fn a_quiet_send_keeps_the_words_typed_and_never_wraps_an_empty_draft() {
		let quiet = SilentState {
			active: true,
			sticky: false,
		};
		assert_eq!(
			quiet.outgoing("hello <@7>").as_deref(),
			Some("@silent hello <@7>")
		);
		// The transport strips the marker and one separator, so the typed text goes out as-is,
		// including its own leading whitespace.
		for draft in ["hi", "  indented\n  ", "<@7> first"] {
			let sent = quiet.outgoing(draft).unwrap();
			assert_eq!(model::message_options::content(&sent), (draft, true));
		}
		// A draft that already asks for quiet is not marked twice, and there is nothing to
		// send quietly out of empty words.
		assert_eq!(quiet.outgoing("@silent already quiet"), None);
		assert_eq!(
			quiet.outgoing("@silently not a marker"),
			Some("@silent @silently not a marker".into())
		);
		assert_eq!(quiet.outgoing(""), None);
		assert_eq!(quiet.outgoing(" \n\t "), None);
		// The switch off leaves the draft alone.
		assert_eq!(SilentState::default().outgoing("hello"), None);
	}

	#[test]
	fn a_one_shot_switch_turns_itself_off_and_a_sticky_one_does_not() {
		let mut state = SilentState {
			active: true,
			sticky: false,
		};
		state.sent();
		assert!(!state.active);
		assert_eq!(state.outgoing("next"), None);
		state.active = true;
		state.sticky = true;
		for _ in 0..3 {
			assert_eq!(state.outgoing("next").as_deref(), Some("@silent next"));
			state.sent();
			assert!(
				state.active,
				"stay silent keeps the switch on after every send"
			);
		}
	}

	#[test]
	fn the_bell_switches_one_message_and_a_right_click_keeps_it_on() {
		let ctx = ctx_with_plugin(true);
		let mut state = SilentState::default();
		for (pass, button) in [
			(0, None),
			(1, Some(egui::PointerButton::Primary)),
			(2, Some(egui::PointerButton::Secondary)),
			(3, Some(egui::PointerButton::Primary)),
		] {
			let events = button
				.map(|button| {
					let pos = egui::pos2(14.0, 14.0);
					vec![
						egui::Event::PointerMoved(pos),
						egui::Event::PointerButton {
							pos,
							button,
							pressed: true,
							modifiers: egui::Modifiers::NONE,
						},
						egui::Event::PointerButton {
							pos,
							button,
							pressed: false,
							modifiers: egui::Modifiers::NONE,
						},
					]
				})
				.unwrap_or_default();
			let output = ctx.run_ui(
				egui::RawInput {
					events,
					screen_rect: Some(egui::Rect::from_min_size(
						egui::Pos2::ZERO,
						egui::vec2(400.0, 100.0),
					)),
					..Default::default()
				},
				|ui| {
					composer_bell_button(ui, &mut state);
				},
			);
			output.drop_without_applying_deltas();
			// A click toggles this message; a right click pins the quiet send on; with the
			// send itself not happening here, a click still turns one message off.
			match pass {
				1 => assert!(state.active && !state.sticky, "a click sends quietly once"),
				2 => assert!(state.active && state.sticky, "a right click stays silent"),
				3 => assert!(
					!state.active && state.sticky,
					"a click still sends this message loudly"
				),
				_ => assert_eq!(state, SilentState::default()),
			}
		}
		state.active = false;
		state.sent();
		assert!(
			!state.active,
			"stay silent with the switch off sends normally"
		);
	}

	#[test]
	fn a_turned_off_plugin_drops_a_switch_it_left_on() {
		let ctx = ctx_with_plugin(false);
		let mut state = SilentState {
			active: true,
			sticky: true,
		};
		let output = ctx.run_ui(Default::default(), |ui| {
			assert!(!composer_bell_button(ui, &mut state));
		});
		output.drop_without_applying_deltas();
		assert_eq!(
			state,
			SilentState::default(),
			"no quiet send outlives the plugin or its stay-silent mode"
		);
	}
}
