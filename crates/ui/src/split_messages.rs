//! SplitLargeMessages: an over-limit draft goes out as a few messages instead of failing.
//! Chunks break at the boundaries a person would choose, keep code fences balanced and never
//! cut through a mention, custom emoji or link. Lengths are Unicode scalar counts, matching the
//! composer's own counter and `model::message_options::valid`.
use crate::design;
use client_core::{Command, State};
use model::Id;
use std::collections::VecDeque;

/// More parts than this are refused: a longer draft is a mistake, not a chat message.
pub const MAX_CHUNKS: usize = 10;

/// One message of the plan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Chunk {
	/// Byte offset in the original text where this chunk's own content starts.
	pub(crate) start: usize,
	/// What to send, with a code fence closed and reopened around the break when needed.
	pub(crate) text: String,
}

/// A split send still being delivered, one message at a time.
#[derive(Default)]
pub(crate) struct Sequence {
	/// Session generation the sequence belongs to.
	pub(crate) generation: u64,
	pub(crate) channel: Option<model::Id>,
	/// Original text, so a failure can hand back exactly what was not sent.
	pub(crate) source: String,
	/// Whether every part is marked quiet, as the composed message was.
	pub(crate) quiet: bool,
	/// Chunks not yet accepted, in order; the front one is in flight or next.
	pub(crate) queue: VecDeque<Chunk>,
	/// Nonce of the chunk awaiting acceptance.
	pub(crate) in_flight: Option<String>,
	/// Text of the chunk awaiting acceptance, to spot a send the host handed back.
	pub(crate) in_flight_text: String,
	/// Filenames that ride with the final message.
	pub(crate) attachments: Vec<String>,
}

impl Sequence {
	pub(crate) fn active(&self) -> bool {
		self.channel.is_some()
	}

	pub(crate) fn clear(&mut self) {
		*self = Self::default();
	}
}

/// Splits `text` into at most [`MAX_CHUNKS`] messages of at most `limit` characters each.
/// `None` means it would take more parts than that.
pub(crate) fn plan(text: &str, limit: usize) -> Option<Vec<Chunk>> {
	if limit == 0 {
		return None;
	}
	let mut chunks = Vec::new();
	let mut cursor = 0usize;
	while cursor < text.len() {
		if chunks.len() == MAX_CHUNKS {
			return None;
		}
		let rest = &text[cursor..];
		// Inside code from an earlier chunk, this one reopens the fence with its language.
		let prefix = fence_at(text, cursor)
			.map(|language| format!("```{language}\n"))
			.unwrap_or_default();
		let prefix_chars = prefix.chars().count();
		if prefix_chars + rest.chars().count() <= limit {
			// The last chunk needs no closing fence: Discord ends an open block with the message.
			let mut chunk = prefix;
			chunk.push_str(rest);
			chunks.push(Chunk {
				start: cursor,
				text: chunk,
			});
			break;
		}
		let mut budget = limit.saturating_sub(prefix_chars).max(1);
		let (mut cut, mut separator) = boundary(rest, budget, limit);
		let mut body = rest[..cut].trim_end();
		let close = fence_at(text, cursor + cut).is_some().then_some("\n```");
		let mut sent_chars =
			prefix_chars + body.chars().count() + close.map_or(0, |c| c.chars().count());
		// The closing fence is part of the message too, so shrink the body until it fits.
		while sent_chars > limit && budget > 1 {
			budget = budget.saturating_sub(sent_chars - limit).max(1);
			(cut, separator) = boundary(rest, budget, limit);
			body = rest[..cut].trim_end();
			sent_chars = prefix_chars
				+ body.chars().count()
				+ fence_at(text, cursor + cut).map_or(0, |_| "\n```".chars().count());
		}
		if cut == 0 {
			return None;
		}
		let mut chunk = prefix;
		chunk.push_str(body);
		if fence_at(text, cursor + cut).is_some() {
			chunk.push_str("\n```");
		}
		chunks.push(Chunk {
			start: cursor,
			text: chunk,
		});
		cursor = (cursor + cut + separator).min(text.len());
	}
	if chunks.is_empty() {
		chunks.push(Chunk::default());
	}
	Some(chunks)
}

/// The best cut within the first `budget` characters of `rest`, and how many bytes of
/// separator it consumes. Preference is a blank line, then a line break, then a space; with
/// none, a hard cut that still leaves a whole mention, emoji or link for the next chunk.
fn boundary(rest: &str, budget: usize, limit: usize) -> (usize, usize) {
	let window = byte_at_char(rest, budget);
	let (blank, newline, space) = last_boundaries(&rest[..window]);
	if let Some(cut) = blank.filter(|cut| *cut > 0) {
		return (cut, 2);
	}
	if let Some(cut) = newline.filter(|cut| *cut > 0) {
		return (cut, 1);
	}
	if let Some(cut) = space.filter(|cut| *cut > 0) {
		return (cut, 1);
	}
	let cut = window.min(rest.len());
	match token_start(rest, cut) {
		Some(start) if start > 0 && start < cut && cut - start < limit => (start, 0),
		_ => (cut, 0),
	}
}

/// Last byte offsets of `\n\n`, `\n` and ` ` in `window`.
fn last_boundaries(window: &str) -> (Option<usize>, Option<usize>, Option<usize>) {
	let bytes = window.as_bytes();
	let mut blank = None;
	let mut newline = None;
	let mut space = None;
	for (index, byte) in bytes.iter().enumerate() {
		match byte {
			b' ' => space = Some(index),
			b'\n' => {
				newline = Some(index);
				if index > 0 && bytes[index - 1] == b'\n' {
					blank = Some(index - 1);
				}
			}
			_ => {}
		}
	}
	(blank, newline, space)
}

/// Where the token containing `cut` starts, when the cut would land inside a `<...>` mention
/// or custom emoji, or inside a link.
fn token_start(rest: &str, cut: usize) -> Option<usize> {
	let start = match rest[..cut].rfind(char::is_whitespace) {
		Some(index) => index + rest[index..].chars().next().map_or(1, char::len_utf8),
		None => 0,
	};
	if start >= cut {
		return None;
	}
	let word = &rest[start..cut];
	// A `<` with no `>` or whitespace after it means the cut is inside a mention or emoji.
	if let Some(open) = word.rfind('<')
		&& !word[open..].contains('>')
		&& rest[cut..]
			.chars()
			.next()
			.is_some_and(|c| !c.is_whitespace())
	{
		return Some(start + open);
	}
	let tail = &rest[start..];
	let lower = tail
		.get(..lower_ascii_len(tail, 8))
		.unwrap_or(tail)
		.to_ascii_lowercase();
	if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
		return Some(start);
	}
	None
}

/// Byte length of the first `chars` characters of `text`, clipped to its length.
fn byte_at_char(text: &str, chars: usize) -> usize {
	text.char_indices()
		.nth(chars)
		.map_or(text.len(), |(index, _)| index)
}

/// Byte length of at most `chars` ASCII characters, on a char boundary.
fn lower_ascii_len(text: &str, chars: usize) -> usize {
	text.char_indices()
		.take_while(|(index, _)| *index < chars)
		.map(|(index, c)| index + c.len_utf8())
		.last()
		.unwrap_or(0)
}

/// Language tag of the code fence open at `position`, if any.
fn fence_at(text: &str, position: usize) -> Option<&str> {
	let mut open: Option<&str> = None;
	for line in text[..position].split_inclusive('\n') {
		if !line.ends_with('\n') {
			continue;
		}
		let trimmed = line.trim_start();
		if let Some(tag) = trimmed.strip_prefix("```") {
			if open.is_some() {
				open = None;
			} else {
				open = Some(tag.split_whitespace().next().unwrap_or(""));
			}
		}
	}
	open
}

impl crate::MessagingUi {
	/// The text of one part, marked quiet when the composed message was.
	fn split_part(text: &str, quiet: bool) -> String {
		if quiet {
			format!("@silent {text}")
		} else {
			text.to_owned()
		}
	}
	/// Sends an over-limit draft as ordered parts, or refuses one that would need too many.
	pub(crate) fn start_split_send(
		&mut self,
		state: &mut State,
		ctx: &egui::Context,
		channel: Id,
		body: &str,
		quiet: bool,
		commands: &mut Vec<Command>,
	) {
		let Some(chunks) = plan(body, state.content_limit()) else {
			self.toasts.push(
				design::Level::Error,
				crate::i18n::translate_count("split-large-messages-too-long", MAX_CHUNKS, &[]),
			);
			return;
		};
		if chunks.len() <= 1 {
			return;
		}
		let attachments: Vec<String> = self
			.selected_files()
			.into_iter()
			.map(|(name, _)| name)
			.collect();
		let reply = state.reply;
		let first = Self::split_part(&chunks[0].text, quiet);
		let command = match reply {
			Some(reply) => state.prepare_reply_send(reply.target(), &first, reply.mention),
			None => state.prepare_text_send(&first),
		};
		let Some(command) = command else {
			// Nothing was consumed, so the draft stays exactly as it was; only the reason shows.
			self.toasts.push(
				design::Level::Error,
				crate::i18n::translate("split-large-messages-failed"),
			);
			return;
		};
		if reply.is_some() {
			state.reply = None;
		}
		// Only the parts still queued stay, so the composer starts empty like a normal send.
		self.clear_draft(state, channel);
		self.silent.sent();
		self.timeline.follow_latest(state);
		let Some(nonce) = Self::send_nonce(&command) else {
			return;
		};
		self.split_send = Sequence {
			generation: state.generation,
			channel: Some(channel),
			source: body.to_owned(),
			quiet,
			queue: chunks.into_iter().collect(),
			in_flight: Some(nonce),
			in_flight_text: first,
			attachments,
		};
		commands.push(command);
		ctx.request_repaint_after(std::time::Duration::from_millis(120));
	}
	fn send_nonce(command: &Command) -> Option<String> {
		match command {
			Command::Send { nonce, .. } => Some(nonce.clone()),
			_ => None,
		}
	}
	/// Advances a split send once the previous part is accepted, and hands a failed remainder back.
	pub(crate) fn split_tick(
		&mut self,
		state: &mut State,
		ctx: &egui::Context,
		commands: &mut Vec<Command>,
	) {
		if !self.split_send.active() {
			return;
		}
		let Some(channel) = self.split_send.channel else {
			return;
		};
		if self.split_send.generation != state.generation {
			self.split_send.clear();
			return;
		}
		if let Some(nonce) = self.split_send.in_flight.clone() {
			let pending = state.pending.iter().find(|p| p.nonce == nonce);
			match pending.map(|p| p.delivery) {
				Some(model::Delivery::Sending) => {
					ctx.request_repaint_after(std::time::Duration::from_millis(120));
					return;
				}
				Some(model::Delivery::Rejected | model::Delivery::Ambiguous) => {
					state.discard_pending(&nonce);
					let start = self
						.split_send
						.queue
						.front()
						.map_or(self.split_send.source.len(), |chunk| chunk.start);
					self.restore_split(state, channel, start, false);
					return;
				}
				_ => {}
			}
			// The host handed a file send back to the composer instead of failing its row.
			let returned_text = self.split_send.in_flight_text.clone();
			let returned = state.drafts.get(&channel).is_some_and(|draft| {
				!draft.is_empty() && draft.trim_end() == returned_text.trim_end()
			});
			self.split_send.in_flight = None;
			self.split_send.queue.pop_front();
			if returned {
				let start = self
					.split_send
					.queue
					.front()
					.map_or(self.split_send.source.len(), |chunk| chunk.start);
				self.restore_split(state, channel, start, true);
				return;
			}
		}
		self.send_next_split_parts(state, ctx, commands);
	}
	/// Prepares the next queued part, attaching files to the last one.
	fn send_next_split_parts(
		&mut self,
		state: &mut State,
		ctx: &egui::Context,
		commands: &mut Vec<Command>,
	) {
		let Some(channel) = self.split_send.channel else {
			self.split_send.clear();
			return;
		};
		let Some(chunk) = self.split_send.queue.front().cloned() else {
			self.split_send.clear();
			return;
		};
		if state.selected != Some(channel) {
			let start = chunk.start;
			self.restore_split(state, channel, start, false);
			return;
		}
		let text = Self::split_part(&chunk.text, self.split_send.quiet);
		let attach = self.split_send.queue.len() == 1 && !self.split_send.attachments.is_empty();
		let command = if attach {
			// Attachments ride on the final part; nothing is staged until that send is made.
			if state
				.drafts
				.get(&channel)
				.is_some_and(|draft| !draft.is_empty())
			{
				let start = chunk.start;
				self.restore_split(state, channel, start, false);
				return;
			}
			let names: Vec<&str> = self
				.split_send
				.attachments
				.iter()
				.map(String::as_str)
				.collect();
			state.drafts.insert(channel, text.clone());
			let command = state.prepare_send_with_attachments(&names);
			if command.is_none() {
				state.drafts.remove(&channel);
			}
			command
		} else {
			state.prepare_text_send(&text)
		};
		let Some(command) = command else {
			let start = chunk.start;
			self.restore_split(state, channel, start, false);
			return;
		};
		if attach {
			self.stage_pending_upload(ctx, &command);
		}
		let Some(nonce) = Self::send_nonce(&command) else {
			return;
		};
		self.split_send.in_flight = Some(nonce);
		self.split_send.in_flight_text = text;
		commands.push(command);
		ctx.request_repaint_after(std::time::Duration::from_millis(120));
	}
	/// Stops the split send and, on failure, hands the unsent remainder back to the composer.
	fn restore_split(&mut self, state: &mut State, channel: Id, start: usize, returned: bool) {
		let source = std::mem::take(&mut self.split_send.source);
		let mut draft = state.drafts.remove(&channel).unwrap_or_default();
		if let Some(rest) = source.get(start..).filter(|rest| !rest.is_empty()) {
			if !draft.is_empty() {
				draft.push_str("\n\n");
			}
			draft.push_str(rest);
		}
		let failed = !returned && start < source.len();
		if !draft.is_empty() && (state.drafts.contains_key(&channel) || state.drafts.len() < 64) {
			state.drafts.insert(channel, draft);
			self.draft_changes.push(channel);
		}
		self.split_send.clear();
		if failed || returned {
			self.toasts.push(
				design::Level::Error,
				crate::i18n::translate("split-large-messages-failed"),
			);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sent(text: &str, limit: usize) -> Vec<String> {
		plan(text, limit)
			.expect("within the chunk cap")
			.into_iter()
			.map(|chunk| chunk.text)
			.collect()
	}

	#[test]
	fn splits_at_a_blank_line_before_a_line_break_and_a_space() {
		// The blank line sits last within the first 40 characters.
		let text = "first line\nsecond line\n\nthird line\nfourth line";
		let chunks = sent(text, 30);
		assert_eq!(
			chunks,
			["first line\nsecond line", "third line\nfourth line"]
		);

		// No blank line inside the window, so the last line break wins over earlier spaces.
		let text = "alpha beta\ngamma delta epsilon";
		let chunks = sent(text, 24);
		assert_eq!(chunks, ["alpha beta", "gamma delta epsilon"]);

		// Only spaces fit, so break at the last one that does.
		let text = "one two three four five";
		let chunks = sent(text, 14);
		assert_eq!(chunks, ["one two three", "four five"]);
	}

	#[test]
	fn closes_and_reopens_a_code_fence_with_its_language() {
		let text = format!("before\n```rust\n{}\n```\nafter", "let x = 1;\n".repeat(6));
		let chunks = sent(&text, 40);
		assert!(chunks.len() > 1);
		for chunk in &chunks {
			assert!(chunk.chars().count() <= 40, "{chunk:?}");
		}
		assert!(chunks[0].contains("```rust\nlet x = 1;"), "{:?}", chunks[0]);
		assert!(chunks[0].ends_with("```"), "closed: {:?}", chunks[0]);
		// The following chunk starts by reopening, and the original close is never duplicated.
		assert!(
			chunks[1].starts_with("```rust\n"),
			"reopened: {:?}",
			chunks[1]
		);
		assert_eq!(
			chunks
				.iter()
				.flat_map(|chunk| chunk.lines())
				.filter(|line| line.starts_with("```"))
				.count(),
			chunks.len() * 2,
			"every message that holds code opens and closes one fence"
		);
	}

	#[test]
	fn a_hard_cut_leaves_a_mention_whole() {
		let text = format!("{}{}", "a".repeat(16), "<@1234567890>");
		let chunks = sent(&text, 20);
		assert_eq!(chunks, ["a".repeat(16), "<@1234567890>".to_owned()]);
		assert!(!chunks.iter().any(|chunk| {
			let open = chunk.matches('<').count();
			let close = chunk.matches('>').count();
			open != close
		}));
	}

	#[test]
	fn refuses_more_than_the_chunk_cap() {
		let limit = 20;
		assert!(plan(&"x".repeat(limit * MAX_CHUNKS), limit).is_some());
		assert!(plan(&"x".repeat(limit * MAX_CHUNKS + 1), limit).is_none());
	}

	#[test]
	fn counts_unicode_scalars_like_the_composer_counter() {
		for limit in [10usize, 2000] {
			let at_limit = "🦀é".repeat(limit / 2 + limit % 2);
			let at_limit = at_limit.chars().take(limit).collect::<String>();
			assert_eq!(at_limit.chars().count(), limit);
			assert_eq!(
				sent(&at_limit, limit).len(),
				1,
				"the counter's limit fits one message"
			);

			let over = format!("{at_limit}x");
			let chunks = sent(&over, limit);
			assert_eq!(chunks.len(), 2);
			for chunk in &chunks {
				assert!(chunk.chars().count() <= limit, "{chunk:?}");
			}
		}
	}
}
