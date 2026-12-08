//! Opt-in message translation. Translations live only in a bounded, memory-only cache: a
//! translated message is never written to disk, and only the text of a message the person asks
//! to translate leaves the machine.
use crate::{design, extensions_ui::AlternativeView, i18n::Language};
use model::Id;
use std::collections::BTreeMap;

/// Most translations kept at once; the oldest message ids go first.
const MAX_ENTRIES: usize = 128;
/// Most text kept across all translations, so a long session cannot grow without bound.
const MAX_BYTES: usize = 256 * 1024;

/// Target languages offered in the settings dialog, as BCP-47 tags.
pub const TARGET_LANGUAGES: [&str; 14] = [
	"en", "es", "fr", "de", "pt-BR", "ru", "ja", "ko", "zh-CN", "tr", "pl", "it", "cs", "vi",
];

/// One cached translation of one message.
pub struct TranslateEntry {
	pub channel: Id,
	pub original: String,
	pub translated: String,
	pub target: String,
	pub detected: Option<String>,
	pub show: bool,
}

impl TranslateEntry {
	/// Text kept for this entry, without per-field allocation overhead.
	fn bytes(&self) -> usize {
		self.original.len()
			+ self.translated.len()
			+ self.target.len()
			+ self.detected.as_deref().map_or(0, str::len)
	}
}

/// Translation state for the running session: the chosen target language, the message being
/// translated, and a bounded cache of results the message list can show.
pub struct TranslateState {
	pub target_language: String,
	pub pending: Option<Id>,
	pub clear_requested: bool,
	entries: BTreeMap<Id, TranslateEntry>,
	total_bytes: usize,
}

impl Default for TranslateState {
	fn default() -> Self {
		Self {
			target_language: "en".into(),
			pending: None,
			clear_requested: false,
			entries: BTreeMap::new(),
			total_bytes: 0,
		}
	}
}

impl TranslateState {
	/// Seed the saved target language on start. An absent tag, or one this build no longer
	/// offers, keeps English rather than sending messages to an unknown language.
	pub fn seed_target_language(&mut self, stored: Option<&str>) {
		if let Some(tag) = stored.filter(|tag| TARGET_LANGUAGES.contains(tag)) {
			self.target_language = tag.to_owned();
		}
	}

	/// Cache a finished translation, replacing any earlier result for the message and evicting
	/// the oldest entries until both the item and byte caps hold.
	pub fn insert(
		&mut self,
		message_id: Id,
		channel: Id,
		original: String,
		translated: String,
		target: String,
		detected: Option<String>,
	) {
		if let Some(old) = self.entries.remove(&message_id) {
			self.total_bytes = self.total_bytes.saturating_sub(old.bytes());
		}
		let entry = TranslateEntry {
			channel,
			original,
			translated,
			target,
			detected,
			show: true,
		};
		let bytes = entry.bytes();
		// A single oversized result is dropped rather than kept by evicting everything else.
		if bytes > MAX_BYTES {
			return;
		}
		while !self.entries.is_empty()
			&& (self.entries.len() >= MAX_ENTRIES || self.total_bytes + bytes > MAX_BYTES)
		{
			if let Some((_, oldest)) = self.entries.pop_first() {
				self.total_bytes = self.total_bytes.saturating_sub(oldest.bytes());
			}
		}
		self.total_bytes += bytes;
		self.entries.insert(message_id, entry);
	}

	/// Flip whether a message shows its translation. Returns whether it was cached at all.
	pub fn toggle(&mut self, message_id: Id) -> bool {
		let Some(entry) = self.entries.get_mut(&message_id) else {
			return false;
		};
		entry.show = !entry.show;
		true
	}

	/// Forget every translation, for the "Clear translations" action.
	pub fn clear(&mut self) {
		self.entries.clear();
		self.total_bytes = 0;
		self.pending = None;
	}

	/// The cached translations for `channel`, or for every channel when it is `None`, shaped for
	/// the message list's text alternatives.
	pub(crate) fn to_alternatives(&self, channel: Option<Id>) -> BTreeMap<Id, AlternativeView> {
		self.entries
			.iter()
			.filter(|(_, entry)| channel.is_none_or(|channel| entry.channel == channel))
			.map(|(message_id, entry)| {
				let note = format!(
					"{} → {}",
					entry.detected.as_deref().unwrap_or("auto"),
					entry.target
				);
				// AlternativeView has no constructor, so its fields must be visible to this module.
				let alternative = AlternativeView {
					plugin: "translate".into(),
					plugin_name: "Translate".into(),
					note: note.into(),
					text: entry.translated.clone().into(),
					show: entry.show,
					channel: entry.channel,
					original: entry.original.clone().into(),
				};
				(*message_id, alternative)
			})
			.collect()
	}
}

/// The Translate plugin's settings: the privacy note, the target language and a way to forget
/// everything cached this session.
pub fn settings_ui(ui: &mut egui::Ui, state: &mut TranslateState, language: Language) {
	design::hint(ui, &language.text("translate-privacy-note"));
	ui.add_space(6.0);
	design::row(
		ui,
		&language.text("translate-target-language"),
		None,
		|ui| {
			let selected = TARGET_LANGUAGES
				.iter()
				.find(|tag| state.target_language.as_str() == **tag)
				.copied()
				.unwrap_or(TARGET_LANGUAGES[0]);
			design::Select::from_id_salt("translate-target-language")
				.width(150.0)
				.selected_text(egui::RichText::new(selected).size(14.0))
				.show_ui(ui, |ui| {
					for tag in TARGET_LANGUAGES {
						ui.selectable_value(
							&mut state.target_language,
							tag.to_owned(),
							egui::RichText::new(tag).size(14.0),
						);
					}
				});
		},
	);
	ui.add_space(10.0);
	if design::button(
		ui,
		&language.text("translate-clear-cache"),
		design::ButtonKind::Outline,
	)
	.clicked()
	{
		state.clear_requested = true;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_saved_target_language_is_seeded_only_when_it_is_offered() {
		let mut state = TranslateState::default();
		assert_eq!(state.target_language, "en");
		state.seed_target_language(Some("pt-BR"));
		assert_eq!(state.target_language, "pt-BR");
		// A language this build no longer offers, or a hand-edited value, keeps the choice.
		for absent in [Some("xx-not-offered"), Some(""), None] {
			state.seed_target_language(absent);
			assert_eq!(state.target_language, "pt-BR");
		}
	}
}
