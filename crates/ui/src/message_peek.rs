//! MessagePeek: one safe line of the latest message under each direct conversation in the
//! Home list. It only reads message payloads the client already holds, so a conversation with
//! no loaded page simply has no preview.
use crate::markdown::{FormatCache, Formatted};
use crate::mentions::MentionSource;
use client_core::State;
use model::{Channel, Message};
use std::sync::Arc;

/// Upper bound for one preview line before the label's own ellipsis; keeps cached text small.
const MAX_PREVIEW_CHARS: usize = 160;

#[derive(Clone)]
pub(crate) struct Preview {
	pub text: Arc<str>,
	pub time: Arc<str>,
}

/// The conversation's latest message preview, or `None` when nothing is loaded or a hidden
/// blocked author wrote it. `now` is Unix milliseconds.
pub(crate) fn preview(
	ui: &egui::Ui,
	state: &State,
	formatted: &mut FormatCache,
	channel: &Channel,
	message: &Message,
	now: i64,
	hide_blocked: bool,
) -> Option<Preview> {
	if hide_blocked && state.user_blocked(message.author.id) == Some(true) {
		return None;
	}
	let own = state
		.user
		.as_ref()
		.is_some_and(|user| user.id == message.author.id);
	let mut text = body(ui, state, formatted, channel, message)?;
	if own {
		text = crate::i18n::translate_args("message-peek-you", &[("preview", text.as_str())]);
	}
	Some(Preview {
		text: text.into(),
		time: relative(now.saturating_sub(model::threads::snowflake_ms(message.id))).into(),
	})
}

/// Markdown-free text, a spoiler placeholder, or what a text-less message carries.
fn body(
	ui: &egui::Ui,
	state: &State,
	formatted: &mut FormatCache,
	channel: &Channel,
	message: &Message,
) -> Option<String> {
	if crate::embeds::has_spoilers(message) {
		return Some(crate::i18n::translate("message-peek-spoiler"));
	}
	let text = if message.is_system() {
		crate::i18n::message_text(message).into_owned()
	} else {
		let source = MentionSource {
			state,
			channel: channel.id,
		};
		let mut job = egui::text::LayoutJob::default();
		let emojis = formatted
			.get(
				message.id,
				&message.content,
				crate::built_in_plugins::on(ui.ctx(), crate::built_in_plugins::MARKDOWN_TABLES),
			)
			.append_inline_preview(
				&mut job,
				ui,
				&message.mentions,
				Some(&source),
				crate::mentions::known_roles(state, channel.id),
				&state.channels,
			);
		Formatted::inline_preview_text(&job, &emojis)
	};
	let text = one_line(&text);
	if !text.is_empty() {
		return Some(text);
	}
	if !message.attachments.is_empty() {
		return Some(crate::i18n::translate("message-peek-sent-attachment"));
	}
	(!message.sticker_items.is_empty()).then(|| crate::i18n::translate("message-peek-sent-sticker"))
}

/// Collapse every whitespace run to one space and bound the kept text.
fn one_line(text: &str) -> String {
	let mut out = String::with_capacity(text.len().min(MAX_PREVIEW_CHARS * 4));
	for word in text.split_whitespace() {
		if !out.is_empty() {
			out.push(' ');
		}
		out.push_str(word);
		if out.chars().count() >= MAX_PREVIEW_CHARS {
			break;
		}
	}
	if let Some((index, _)) = out.char_indices().nth(MAX_PREVIEW_CHARS) {
		out.truncate(index);
	}
	out
}

/// Compact list timestamp: `now`, `5m`, `3h`, `2d`.
pub(crate) fn relative(elapsed_ms: i64) -> String {
	let seconds = elapsed_ms.max(0) / 1000;
	if seconds < 60 {
		crate::i18n::translate("message-peek-time-now")
	} else if seconds < 3_600 {
		count("message-peek-time-minutes", seconds / 60)
	} else if seconds < 86_400 {
		count("message-peek-time-hours", seconds / 3_600)
	} else {
		count("message-peek-time-days", (seconds / 86_400).min(999))
	}
}

fn count(key: &str, value: i64) -> String {
	let value = value.to_string();
	crate::i18n::translate_args(key, &[("count", value.as_str())])
}

#[cfg(test)]
mod tests {
	use super::*;
	use client_core::Envelope;
	use model::{Id, User};

	fn owner() -> User {
		User {
			username: None,
			primary_guild: None,
			cosmetics: None,
			id: Id(1),
			name: "Owner".into(),
			avatar: None,
			webhook: false,
			kind: Default::default(),
			discriminator: 0,
		}
	}
	fn state() -> State {
		State {
			user: Some(owner()),
			..State::default()
		}
	}
	fn channel() -> Channel {
		Channel {
			nsfw: false,
			topic: String::new(),
			user_limit: None,
			bitrate: None,
			slowmode: 0,
			id: Id(10),
			guild: None,
			parent_id: None,
			position: 0,
			name: "Synthetic DM".into(),
			kind: 1,
			recipients: vec![],
			icon: None,
			member_list_id: None,
			tags: None,
			message_count: None,
			last_message: None,
		}
	}
	fn message(author: u64, content: &str) -> Message {
		Message {
			poll: None,
			sticker_items: Vec::new(),
			id: Id(1_700_000_000_000 << 22),
			channel: Id(10),
			author: User {
				id: Id(author),
				..owner()
			},
			content: content.into(),
			reactions: None,
			author_nick: None,
			author_roles: vec![],
			mention_roles: vec![],
			mention_everyone: false,
			suppress_notifications: false,
			mentions: vec![],
			edited: false,
			edited_at: None,
			revision: 0,
			nonce: None,
			reply_to: None,
			kind: 0,
			reply_deleted: false,
			interaction: None,
			forwarded: false,
			forward_origin: None,
			unsupported: false,
			components: vec![],
			application_id: None,
			flags: 0,
			ephemeral: false,
			extra_content: Default::default(),
			embeds: vec![],
			attachments: vec![],
			embeds_suppressed: false,
		}
	}

	fn text_of(message: &Message, hide_blocked: bool) -> Option<String> {
		let ctx = egui::Context::default();
		let mut result = None;
		let state = state();
		let channel = channel();
		let output = ctx.run_ui(Default::default(), |ui| {
			let mut formatted = FormatCache::default();
			result = preview(
				ui,
				&state,
				&mut formatted,
				&channel,
				message,
				1_700_000_000_000,
				hide_blocked,
			);
		});
		output.drop_without_applying_deltas();
		result.map(|preview| plain(&preview.text))
	}

	/// Fluent isolates placeables with bidi marks; the painted string carries them harmlessly.
	fn plain(text: &str) -> String {
		text.chars()
			.filter(|c| !matches!(c, '\u{2066}'..='\u{2069}'))
			.collect()
	}

	#[test]
	fn previews_strip_markdown_hide_spoilers_and_name_empty_media() {
		assert_eq!(
			text_of(&message(2, "**bold** and *italic* and `code`"), false).as_deref(),
			Some("bold and italic and code")
		);
		assert_eq!(
			text_of(&message(2, "look ||secret|| here"), false).as_deref(),
			Some("Spoiler")
		);
		let mut attachment = message(2, "");
		attachment.attachments.push(model::Attachment {
			id: Id(50),
			filename: "synthetic.png".into(),
			description: None,
			content_type: None,
			size: 1,
			media: model::EmbedMedia {
				url: Some("https://example.invalid/synthetic.png".into()),
				proxy_url: None,
				width: 1,
				height: 1,
				placeholder: Vec::new(),
			},
			spoiler: false,
			duration_ms: None,
			waveform: Vec::new(),
		});
		assert_eq!(
			text_of(&attachment, false).as_deref(),
			Some("Sent an attachment")
		);
		let mut sticker = message(2, "   ");
		sticker.sticker_items.push(model::Sticker {
			id: Id(60),
			name: "synthetic".into(),
			description: String::new(),
			tags: String::new(),
			format_type: 1,
			guild_id: None,
			pack_id: None,
			available: true,
		});
		assert_eq!(text_of(&sticker, false).as_deref(), Some("Sent a sticker"));
	}

	#[test]
	fn own_messages_are_prefixed_and_hidden_blocked_authors_have_no_preview() {
		assert_eq!(
			text_of(&message(1, "hello"), false).as_deref(),
			Some("You: hello")
		);
		let mut state = state();
		state.apply(Envelope {
			generation: state.generation,
			event: client_core::Event::UserAction(client_core::user_actions::Event::Relationships(
				Some(vec![(Id(2), true)]),
			)),
		});
		let ctx = egui::Context::default();
		let channel = channel();
		let message = message(2, "hidden");
		let mut formatted = FormatCache::default();
		let mut hidden = false;
		let output = ctx.run_ui(Default::default(), |ui| {
			hidden = preview(
				ui,
				&state,
				&mut formatted,
				&channel,
				&message,
				1_700_000_000_000,
				true,
			)
			.is_none();
		});
		output.drop_without_applying_deltas();
		assert!(hidden);
	}

	#[test]
	fn list_times_stay_short() {
		assert_eq!(plain(&relative(30_000)), "now");
		assert_eq!(plain(&relative(5 * 60_000)), "5m");
		assert_eq!(plain(&relative(3 * 3_600_000)), "3h");
		assert_eq!(plain(&relative(2 * 86_400_000)), "2d");
	}
}
