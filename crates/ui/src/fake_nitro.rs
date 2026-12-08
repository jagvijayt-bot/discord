//! FakeNitro's send path: custom emoji markup that this account cannot use natively becomes
//! the same public artwork link the picker already sends. Discord never applies a Nitro
//! entitlement check to an ordinary image or named link, and Serein draws that link as the
//! emoji in its own transcript.
use client_core::State;
use model::{Id, ImageShare};

/// One `<:name:id>` or `<a:name:id>` token, borrowing the emoji parser's bounds.
fn markup(text: &str) -> Option<(Id, bool, &str, usize)> {
	let (id, len) = crate::emoji::custom_prefix(text)?;
	let token = text.get(..len)?;
	let animated = token.starts_with("<a:");
	let prefix = if animated { 3 } else { 2 };
	let inner = token.get(prefix..len.checked_sub(1)?)?;
	let (name, _) = inner.rsplit_once(':')?;
	Some((id, animated, name, len))
}

/// Byte ranges Discord draws as code, so markup inside them stays literal. A run of `n`
/// backticks closes on the next run of exactly `n`, an escaped backtick never opens one, and
/// an unclosed run of three or more protects the rest of the message, as `emoticons` does for
/// the same text.
fn code_spans(text: &str) -> Vec<(usize, usize)> {
	let mut runs = Vec::new();
	let mut offset = 0;
	while let Some(at) = text[offset..].find('`') {
		let start = offset + at;
		let end = start
			+ text[start..]
				.bytes()
				.take_while(|byte| *byte == b'`')
				.count();
		runs.push((start, end, None));
		offset = end;
	}
	let mut next = std::collections::HashMap::new();
	for (start, end, closing) in runs.iter_mut().rev() {
		*closing = next.insert(*end - *start, *end);
	}
	let mut spans = Vec::new();
	let mut covered = 0;
	for (start, end, closing) in runs {
		if start < covered {
			continue;
		}
		let escaped = text[..start]
			.bytes()
			.rev()
			.take_while(|byte| *byte == b'\\')
			.count()
			% 2
			== 1;
		// Unmatched inline ticks are literal, so only a fence protects through EOF.
		if !escaped && (end - start >= 3 || closing.is_some()) {
			let close = closing.unwrap_or(text.len());
			spans.push((start, close));
			covered = close;
		}
	}
	spans
}

/// Rewrites every custom emoji this account cannot send natively. Returns `None` when the
/// message already sends as typed. Code spans and escaped markup stay literal, as they do
/// when Discord parses the message.
pub(crate) fn rewrite(content: &str, state: &State, channel: Id) -> Option<String> {
	if !content.contains('<') {
		return None;
	}
	let spans = if content.contains('`') {
		code_spans(content)
	} else {
		Vec::new()
	};
	let mut output = String::with_capacity(content.len());
	let mut cursor = 0;
	let mut changed = false;
	while let Some(relative) = content[cursor..].find('<') {
		let start = cursor + relative;
		output.push_str(&content[cursor..start]);
		let escaped = content[..start]
			.bytes()
			.rev()
			.take_while(|byte| *byte == b'\\')
			.count()
			% 2
			== 1;
		let code = spans
			.iter()
			.any(|(open, close)| (*open..*close).contains(&start));
		let Some((id, animated, name, len)) = markup(&content[start..]) else {
			output.push('<');
			cursor = start + 1;
			continue;
		};
		let known = state.custom_emoji(id);
		let native = known
			.is_some_and(|(guild, emoji)| state.can_send_custom_emoji(channel, guild.id, emoji));
		// The catalog knows whether the artwork is really animated; a hand-typed token may
		// disagree with it, and the CDN route must match the artwork, not the token.
		let animated = known.map_or(animated, |(_, emoji)| emoji.animated);
		if code || escaped || native {
			output.push_str(&content[start..start + len]);
		} else if let Some(link) = (ImageShare::Emoji { id, animated }).markdown(name) {
			output.push_str(&link);
			changed = true;
		} else {
			output.push_str(&content[start..start + len]);
		}
		cursor = start + len;
	}
	output.push_str(&content[cursor..]);
	changed.then_some(output)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn wave() -> &'static str {
		"[wave](https://cdn.discordapp.com/emojis/9002.gif?size=64)"
	}

	#[test]
	fn unknown_emoji_markup_becomes_public_artwork() {
		let state = test_support::demo_state();
		let channel = state.selected.unwrap();
		assert_eq!(rewrite("plain", &state, channel), None);
		assert_eq!(
			rewrite("hi <:wave:9002>", &state, channel).as_deref(),
			Some("hi [wave](https://cdn.discordapp.com/emojis/9002.gif?size=64)")
		);
		assert_eq!(
			rewrite("<a:party:9002>", &state, channel).as_deref(),
			Some("[party](https://cdn.discordapp.com/emojis/9002.gif?size=64)")
		);
		assert_eq!(
			rewrite("<:unknown:7777>", &state, channel).as_deref(),
			Some("[unknown](https://cdn.discordapp.com/emojis/7777.png?size=64)")
		);
	}

	#[test]
	fn native_emoji_stay_markup_and_borrowed_ones_do_not() {
		let mut state = test_support::demo_state();
		state
			.permissions
			.replace(test_support::permission_snapshot(&state))
			.unwrap();
		let channel = state.selected.unwrap();
		// The demo server's static emoji is native to its own text channels.
		assert_eq!(rewrite("hi <:serein_wave:9001>", &state, channel), None);
		// Its animated one needs Nitro, and a direct message can never use server emoji.
		assert_eq!(
			rewrite("<:serein_party:9002>", &state, channel).as_deref(),
			Some("[serein\\_party](https://cdn.discordapp.com/emojis/9002.gif?size=64)")
		);
		let dm = Id(22);
		assert_eq!(
			rewrite("<:serein_wave:9001>", &state, dm).as_deref(),
			Some("[serein\\_wave](https://cdn.discordapp.com/emojis/9001.png?size=64)")
		);
	}

	#[test]
	fn code_and_escaped_markup_stay_literal() {
		let state = test_support::demo_state();
		let channel = state.selected.unwrap();
		assert_eq!(rewrite("`<:wave:9002>`", &state, channel), None);
		assert_eq!(rewrite("\\<:wave:9002>", &state, channel), None);
		assert_eq!(
			rewrite("`code` <:wave:9002>", &state, channel).as_deref(),
			Some(format!("`code` {}", wave()).as_str())
		);
	}

	#[test]
	fn unmatched_or_escaped_ticks_do_not_open_code() {
		let state = test_support::demo_state();
		let channel = state.selected.unwrap();
		// A lone tick is literal, so the emoji after it still converts.
		assert_eq!(
			rewrite("a ` b <:wave:9002>", &state, channel).as_deref(),
			Some(format!("a ` b {}", wave()).as_str())
		);
		// An escaped tick is a character, not a delimiter.
		assert_eq!(
			rewrite("\\`<:wave:9002>`", &state, channel).as_deref(),
			Some(format!("\\`{}`", wave()).as_str())
		);
		// Runs close only on a run of the same length.
		assert_eq!(
			rewrite("`` <:wave:9002> ` <:wave:9002>", &state, channel).as_deref(),
			Some(format!("`` {} ` {}", wave(), wave()).as_str())
		);
		// A matched longer run protects the emoji between its delimiters.
		assert_eq!(rewrite("```` <:wave:9002> ````", &state, channel), None);
		assert_eq!(
			rewrite("````\n<:wave:9002>\n```` ok <:wave:9002>", &state, channel).as_deref(),
			Some(format!("````\n<:wave:9002>\n```` ok {}", wave()).as_str()),
			"a fence protects through its own closing run"
		);
		assert_eq!(
			rewrite("```js\n<:wave:9002>``` <:wave:9002>", &state, channel).as_deref(),
			Some(format!("```js\n<:wave:9002>``` {}", wave()).as_str())
		);
	}
}
