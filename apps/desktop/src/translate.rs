//! Opt-in inline message translation for the message context menu.
//!
//! Privacy contract: translation is off by default. When the owner explicitly asks to
//! translate one message, the bridge sends **only** that message's text and the target
//! BCP-47 language code to `https://translate.googleapis.com/translate_a/single` — no Discord
//! token, author, channel or guild, message ID or cookies travel with the request, and
//! nothing (request or response) is written to disk. The result is parsed in memory, at most
//! 64 finished translations are kept for this session, and a failed lookup is remembered
//! instead of retried.
#![forbid(unsafe_code)]
use std::{
	collections::VecDeque,
	sync::{OnceLock, mpsc},
	time::Duration,
};

const ENDPOINT: &str = "https://translate.googleapis.com/translate_a/single";
const USER_AGENT: &str = concat!("MelonDiscord/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest message text that may be sent; longer text is rejected before any request.
pub const MAX_INPUT_BYTES: usize = 2048;
/// Largest response body read; a longer one is dropped unread.
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
/// Finished translations kept in memory for the session.
const MAX_CACHE: usize = 64;

fn client() -> Option<wreq::Client> {
	static CLIENT: OnceLock<Option<wreq::Client>> = OnceLock::new();
	CLIENT
		.get_or_init(|| {
			wreq::Client::builder()
				.user_agent(USER_AGENT)
				.https_only(true)
				.redirect(wreq::redirect::Policy::none())
				.retry(wreq::retry::Policy::never())
				.no_gzip()
				.connect_timeout(CONNECT_TIMEOUT)
				.timeout(TIMEOUT)
				.build()
				.ok()
		})
		.clone()
}

/// One finished translation, keyed by message and target language.
#[derive(Clone)]
pub struct TranslateResult {
	pub message_id: model::Id,
	pub channel_id: model::Id,
	pub target_lang: String,
	/// Source language the endpoint detected, when it reports one.
	pub detected_lang: Option<String>,
	pub translated: Result<String, String>,
}

/// Bounded translation requests that run off the UI thread, one at a time.
pub struct TranslateBridge {
	in_flight: Option<((model::Id, String), tokio::task::JoinHandle<()>)>,
	tx: mpsc::Sender<TranslateResult>,
	rx: mpsc::Receiver<TranslateResult>,
	ready: VecDeque<TranslateResult>,
	cache: Vec<TranslateResult>,
}

impl Default for TranslateBridge {
	fn default() -> Self {
		let (tx, rx) = mpsc::channel();
		Self {
			in_flight: None,
			tx,
			rx,
			ready: VecDeque::new(),
			cache: Vec::new(),
		}
	}
}

impl TranslateBridge {
	/// Translates `text` into `target_lang` for `msg_id`.
	///
	/// Returns immediately. A cached result is queued for `poll`; otherwise the previous
	/// request is abandoned and the new one runs on `runtime`. Text that is empty, too long
	/// or paired with an invalid language code is dropped without any network request.
	pub fn request(
		&mut self,
		msg_id: model::Id,
		channel: model::Id,
		text: String,
		target_lang: String,
		runtime: &tokio::runtime::Runtime,
		ctx: &eframe::egui::Context,
	) {
		let text = text.trim().to_owned();
		let Some(url) = request_url(&text, &target_lang) else {
			return;
		};
		let key = (msg_id, target_lang.clone());
		if self
			.in_flight
			.as_ref()
			.is_some_and(|(busy, _)| *busy == key)
		{
			return;
		}
		if let Some(cached) = self
			.cache
			.iter()
			.find(|entry| entry.message_id == msg_id && entry.target_lang == target_lang)
		{
			self.ready.push_back(cached.clone());
			ctx.request_repaint();
			return;
		}
		self.abort();
		let tx = self.tx.clone();
		let ctx = ctx.clone();
		let handle = runtime.spawn(async move {
			let (detected_lang, translated) = translate(url).await;
			let _ = tx.send(TranslateResult {
				message_id: msg_id,
				channel_id: channel,
				target_lang,
				detected_lang,
				translated,
			});
			ctx.request_repaint();
		});
		self.in_flight = Some((key, handle));
	}

	/// The next finished translation, including cached repeats.
	pub fn poll(&mut self) -> Option<TranslateResult> {
		while let Ok(result) = self.rx.try_recv() {
			if self.in_flight.as_ref().is_some_and(|(busy, _)| {
				busy.0 == result.message_id && busy.1 == result.target_lang
			}) {
				self.in_flight = None;
			}
			self.remember(result.clone());
			self.ready.push_back(result);
		}
		self.ready.pop_front()
	}

	/// Abandons the running request; finished and cached results are kept.
	pub fn cancel(&mut self) {
		self.abort();
	}

	/// Abandons the running request and forgets every finished translation.
	pub fn clear(&mut self) {
		self.abort();
		self.ready.clear();
		self.cache.clear();
	}

	fn abort(&mut self) {
		if let Some((_, handle)) = self.in_flight.take() {
			handle.abort();
		}
	}

	fn remember(&mut self, result: TranslateResult) {
		if let Some(entry) = self.cache.iter_mut().find(|entry| {
			entry.message_id == result.message_id && entry.target_lang == result.target_lang
		}) {
			*entry = result;
			return;
		}
		if self.cache.len() >= MAX_CACHE {
			self.cache.remove(0);
		}
		self.cache.push(result);
	}
}

async fn translate(url: url::Url) -> (Option<String>, Result<String, String>) {
	let Some(client) = client() else {
		return (None, Err(UNAVAILABLE.to_owned()));
	};
	let outcome = match tokio::time::timeout(TIMEOUT, read(client, &url)).await {
		Ok(Ok(bytes)) => parse_response(&bytes),
		Ok(Err(error)) => Err(error),
		Err(_) => Err(TIMED_OUT.to_owned()),
	};
	match outcome {
		Ok((translated, detected)) => (detected, Ok(translated)),
		Err(error) => (None, Err(error)),
	}
}

const UNAVAILABLE: &str = "Translation is unavailable; check the network connection";
const TIMED_OUT: &str = "Translation timed out";
const UNREADABLE: &str = "Translation returned an unreadable response";

async fn read(client: wreq::Client, url: &url::Url) -> Result<Vec<u8>, String> {
	let response = client
		.get(url.as_str())
		.send()
		.await
		.map_err(|_| UNAVAILABLE.to_owned())?;
	if response.status() != wreq::StatusCode::OK
		|| response
			.content_length()
			.is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
	{
		return Err(UNAVAILABLE.to_owned());
	}
	let mut bytes = Vec::new();
	let mut body = std::pin::pin!(response.bytes_stream());
	while let Some(chunk) = futures_util::StreamExt::next(&mut body)
		.await
		.transpose()
		.map_err(|_| UNAVAILABLE.to_owned())?
	{
		if chunk.len() > MAX_RESPONSE_BYTES - bytes.len() {
			return Err(UNREADABLE.to_owned());
		}
		bytes.extend_from_slice(&chunk);
	}
	Ok(bytes)
}

/// Builds the request URL, or `None` when nothing may be sent.
fn request_url(text: &str, target: &str) -> Option<url::Url> {
	if text.len() > MAX_INPUT_BYTES || text.trim().is_empty() || !valid_language(target) {
		return None;
	}
	let mut url = url::Url::parse(ENDPOINT).ok()?;
	url.query_pairs_mut()
		.append_pair("client", "gtx")
		.append_pair("sl", "auto")
		.append_pair("tl", target)
		.append_pair("dt", "t")
		.append_pair("q", text);
	Some(url)
}

/// A BCP-47 tag is a short ASCII language code, optionally with subtags.
fn valid_language(code: &str) -> bool {
	(2..=16).contains(&code.len())
		&& code
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Concatenates the translated segments of a `translate_a/single` response.
fn parse_response(bytes: &[u8]) -> Result<(String, Option<String>), String> {
	let root: serde_json::Value =
		serde_json::from_slice(bytes).map_err(|_| UNREADABLE.to_owned())?;
	let segments = root
		.get(0)
		.and_then(serde_json::Value::as_array)
		.ok_or_else(|| UNREADABLE.to_owned())?;
	let mut translated = String::new();
	for segment in segments {
		if let Some(text) = segment.get(0).and_then(serde_json::Value::as_str)
			&& !text.is_empty()
		{
			translated.push_str(text);
		}
	}
	if translated.trim().is_empty() {
		return Err(UNREADABLE.to_owned());
	}
	truncate(&mut translated, MAX_INPUT_BYTES * 2);
	let detected = root
		.get(2)
		.and_then(serde_json::Value::as_str)
		.filter(|code| valid_language(code))
		.map(str::to_owned);
	Ok((translated, detected))
}

/// Truncates without splitting a UTF-8 character.
fn truncate(text: &mut String, limit: usize) {
	if text.len() <= limit {
		return;
	}
	let mut end = limit;
	while !text.is_char_boundary(end) {
		end -= 1;
	}
	text.truncate(end);
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn request_url_pins_the_host_and_rejects_oversized_text() {
		let url = request_url("Hello world", "de").unwrap();
		assert_eq!(url.scheme(), "https");
		assert_eq!(url.host_str(), Some("translate.googleapis.com"));
		assert_eq!(url.path(), "/translate_a/single");
		let query: std::collections::BTreeMap<_, _> = url.query_pairs().into_owned().collect();
		assert_eq!(query["q"], "Hello world");
		assert_eq!(query["tl"], "de");
		assert_eq!(query["sl"], "auto");
		// Nothing leaves the machine for empty, oversized or malformed requests.
		assert!(request_url("   ", "de").is_none());
		assert!(request_url(&"a".repeat(MAX_INPUT_BYTES), "de").is_some());
		assert!(
			request_url(&"a".repeat(MAX_INPUT_BYTES + 1), "de").is_none(),
			"oversized text must be rejected before sending"
		);
		assert!(request_url("hello", "en; drop table").is_none());
		assert!(request_url("hello", "").is_none());
	}

	#[test]
	fn parses_segmented_responses_with_the_detected_language() {
		let bytes = br#"[[["Hallo ","Hello "],["Welt","world"]],null,"en"]"#;
		let (translated, detected) = parse_response(bytes).unwrap();
		assert_eq!(translated, "Hallo Welt");
		assert_eq!(detected.as_deref(), Some("en"));
		// The endpoint sometimes omits the detected language.
		let (translated, detected) = parse_response(br#"[[["Bonjour","Hi"]],null,null]"#).unwrap();
		assert_eq!(translated, "Bonjour");
		assert_eq!(detected, None);
		assert!(parse_response(b"not json").is_err());
		assert!(parse_response(b"{\"error\":true}").is_err());
	}

	#[test]
	fn long_responses_are_bounded_without_splitting_characters() {
		let segment = "é".repeat(MAX_INPUT_BYTES * 2);
		let response = format!(r#"[[["{segment}","x"]],null,"fr"]"#);
		let (translated, detected) = parse_response(response.as_bytes()).unwrap();
		assert_eq!(translated.len(), MAX_INPUT_BYTES * 2);
		assert_eq!(detected.as_deref(), Some("fr"));
		assert!(translated.chars().all(|c| c == 'é'));
	}
}
