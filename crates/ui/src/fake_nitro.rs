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

/// Rewrites every custom emoji this account cannot send natively. Returns `None` when the
/// message already sends as typed. Code spans and escaped markup stay literal, as they do
/// when Discord parses the message.
pub(crate) fn rewrite(content: &str, state: &State, channel: Id) -> Option<String> {
	if !content.contains('<') {
		return None;
	}
	let mut output = String::with_capacity(content.len());
	let mut cursor = 0;
	let mut code = false;
	let mut changed = false;
	while let Some(relative) = content[cursor..].find('<') {
		let start = cursor + relative;
		let before = &content[cursor..start];
		for character in before.chars() {
			if character == '`' {
				code = !code;
			}
		}
		output.push_str(before);
		let escaped = content[..start]
			.bytes()
			.rev()
			.take_while(|byte| *byte == b'\\')
			.count()
			% 2
			== 1;
		let Some((id, animated, name, len)) = markup(&content[start..]) else {
			output.push('<');
			cursor = start + 1;
			continue;
		};
		let known = state.custom_emoji(id);
		let native = known.is_some_and(|(guild, emoji)| {
			state.can_send_custom_emoji(channel, guild.id, emoji)
		});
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
	fn code_and_escaped_markup_stay_literal() {
		let state = test_support::demo_state();
		let channel = state.selected.unwrap();
		assert_eq!(rewrite("`<:wave:9002>`", &state, channel), None);
		assert_eq!(rewrite("\\<:wave:9002>", &state, channel), None);
		assert_eq!(
			rewrite("`code` <:wave:9002>", &state, channel).as_deref(),
			Some("`code` [wave](https://cdn.discordapp.com/emojis/9002.gif?size=64)")
		);
	}
}
