//! Synced Spotify lyrics from LRCLIB for the Dynamic Island.
//!
//! Lookups are opt-in. When the owner switches lyrics on, the current track's title, artist,
//! album and duration are sent to `lrclib.net`; nothing else leaves the machine and the
//! response is parsed in memory. Only the current and previous track are cached, one lookup
//! runs off the UI thread at a time, and a failed lookup is not retried.
use std::{
	sync::{Arc, OnceLock, mpsc},
	time::Duration,
};
use ui::spotify_island::SpotifyTrack;
use ui::spotify_lyrics::{Lyrics, Position, Settings};

const ENDPOINT: &str = "https://lrclib.net/api/get";
const USER_AGENT: &str = concat!("MelonDiscord/", env!("CARGO_PKG_VERSION"));
const TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Largest response body read; a longer one is dropped unread.
const MAX_BYTES: usize = 256 * 1024;
/// Longest title, artist or album query value; anything longer is not looked up.
const MAX_FIELD: usize = 256;
/// Current and previous track only.
const MAX_TRACKS: usize = 2;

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

#[derive(Clone)]
struct TrackInfo {
	title: String,
	artist: String,
	album: String,
	duration_ms: u64,
}

impl TrackInfo {
	fn from_track(track: &SpotifyTrack) -> Option<Self> {
		let info = Self {
			title: track.title.trim().to_owned(),
			artist: track.artist.trim().to_owned(),
			album: track.album.trim().to_owned(),
			duration_ms: track.duration_ms,
		};
		(!info.title.is_empty()
			&& info.title.len() <= MAX_FIELD
			&& info.artist.len() <= MAX_FIELD
			&& info.album.len() <= MAX_FIELD)
			.then_some(info)
	}

	/// Album and length keep remasters of the same title apart.
	fn key(&self) -> String {
		format!(
			"{}|{}|{}|{}",
			self.artist.to_lowercase(),
			self.title.to_lowercase(),
			self.album.to_lowercase(),
			self.duration_ms / 1_000
		)
	}
}

fn request_url(info: &TrackInfo) -> Option<url::Url> {
	let mut url = url::Url::parse(ENDPOINT).ok()?;
	{
		let mut query = url.query_pairs_mut();
		query.append_pair("track_name", &info.title);
		query.append_pair("artist_name", &info.artist);
		if !info.album.is_empty() {
			query.append_pair("album_name", &info.album);
		}
		if info.duration_ms >= 1_000 {
			query.append_pair("duration", &(info.duration_ms / 1_000).to_string());
		}
	}
	Some(url)
}

#[derive(serde::Deserialize)]
struct Payload {
	#[serde(default, rename = "syncedLyrics")]
	synced: Option<String>,
	#[serde(default, rename = "plainLyrics")]
	plain: Option<String>,
}

async fn lookup(info: TrackInfo) -> Option<Lyrics> {
	let url = request_url(&info)?;
	let client = client()?;
	tokio::time::timeout(TIMEOUT, read(client, &url, info.duration_ms))
		.await
		.ok()
		.flatten()
}

async fn read(client: wreq::Client, url: &url::Url, duration_ms: u64) -> Option<Lyrics> {
	let response = client.get(url.as_str()).send().await.ok()?;
	if response.status() != wreq::StatusCode::OK
		|| response
			.content_length()
			.is_some_and(|length| length > MAX_BYTES as u64)
	{
		return None;
	}
	let mut bytes = Vec::new();
	let mut body = std::pin::pin!(response.bytes_stream());
	while let Some(chunk) = futures_util::StreamExt::next(&mut body)
		.await
		.transpose()
		.ok()?
	{
		if chunk.len() > MAX_BYTES - bytes.len() {
			return None;
		}
		bytes.extend_from_slice(&chunk);
	}
	let payload: Payload = serde_json::from_slice(&bytes).ok()?;
	let synced = ui::spotify_lyrics::parse_lrc(payload.synced.as_deref().unwrap_or_default());
	if !synced.lines.is_empty() {
		return Some(synced);
	}
	let plain =
		ui::spotify_lyrics::parse_plain(payload.plain.as_deref().unwrap_or_default(), duration_ms);
	(!plain.lines.is_empty()).then_some(plain)
}

/// Whether a track's lookup has finished, and what it found.
enum Fetch {
	Pending,
	/// A finished lookup; `None` means the track has no usable lyrics.
	Ready(Option<Arc<Lyrics>>),
}

struct Entry {
	key: String,
	fetch: Fetch,
}

/// Spotify synced-lyrics cache and background lookups.
///
/// Keeps at most the current and previous track in memory. One lookup runs at a time and is
/// abandoned when the track changes; a failed or empty lookup is remembered for that track,
/// so nothing retries it. Nothing is written to disk.
pub struct LyricsBridge {
	entries: Vec<Entry>,
	in_flight: Option<(String, tokio::task::JoinHandle<()>)>,
	tx: mpsc::Sender<(String, Option<Lyrics>)>,
	rx: mpsc::Receiver<(String, Option<Lyrics>)>,
}

impl Default for LyricsBridge {
	fn default() -> Self {
		let (tx, rx) = mpsc::channel();
		Self {
			entries: Vec::new(),
			in_flight: None,
			tx,
			rx,
		}
	}
}

impl LyricsBridge {
	/// Advances the lookup for `track` and publishes this frame's lyrics for the UI.
	///
	/// `enabled` is the built-in Spotify plugin switch (and a live session). The opt-in in
	/// `settings` and a non-`Off` position decide whether a lookup happens. When they are off,
	/// nothing is fetched and any held lyrics are dropped.
	pub fn sync(
		&mut self,
		enabled: bool,
		settings: Settings,
		track: Option<&SpotifyTrack>,
		runtime: &tokio::runtime::Runtime,
		ctx: &eframe::egui::Context,
	) {
		self.drain();
		let active = enabled && settings.enabled && settings.position != Position::Off;
		let Some(info) = track
			.filter(|track| active && track.is_present() && !track.is_ad)
			.and_then(TrackInfo::from_track)
		else {
			self.abort();
			self.entries.clear();
			ui::spotify_lyrics::publish(ctx, settings, None, String::new());
			return;
		};
		let key = info.key();
		if self.entries.first().map(|entry| entry.key.as_str()) != Some(key.as_str()) {
			if let Some(index) = self.entries.iter().position(|entry| entry.key == key) {
				let entry = self.entries.remove(index);
				self.entries.insert(0, entry);
			} else {
				self.entries.insert(
					0,
					Entry {
						key: key.clone(),
						fetch: Fetch::Pending,
					},
				);
			}
			self.entries.truncate(MAX_TRACKS);
			if self
				.in_flight
				.as_ref()
				.is_some_and(|(busy, _)| busy != &key)
			{
				self.abort();
			}
		}
		if self.in_flight.is_none()
			&& self
				.entries
				.first()
				.is_some_and(|entry| matches!(&entry.fetch, Fetch::Pending))
		{
			self.start(info, key.clone(), runtime, ctx.clone());
		}
		let lyrics = match self.entries.first().map(|entry| &entry.fetch) {
			Some(Fetch::Ready(Some(lyrics))) => Some(Arc::clone(lyrics)),
			_ => None,
		};
		ui::spotify_lyrics::publish(ctx, settings, lyrics, key);
	}

	fn drain(&mut self) {
		while let Ok((key, lyrics)) = self.rx.try_recv() {
			if let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) {
				entry.fetch = Fetch::Ready(lyrics.map(Arc::new));
			}
			if self
				.in_flight
				.as_ref()
				.is_some_and(|(busy, _)| busy == &key)
			{
				self.in_flight = None;
			}
		}
	}

	fn start(
		&mut self,
		info: TrackInfo,
		key: String,
		runtime: &tokio::runtime::Runtime,
		ctx: eframe::egui::Context,
	) {
		let tx = self.tx.clone();
		let sent = key.clone();
		let handle = runtime.spawn(async move {
			let lyrics = lookup(info).await;
			let _ = tx.send((sent, lyrics));
			ctx.request_repaint();
		});
		self.in_flight = Some((key, handle));
	}

	fn abort(&mut self) {
		if let Some((_, handle)) = self.in_flight.take() {
			handle.abort();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn request_keeps_values_in_the_query_and_bounds_the_track_key() {
		let info = TrackInfo {
			title: "Midnight City".into(),
			artist: "M83".into(),
			album: "Hurry Up, We're Dreaming".into(),
			duration_ms: 243_500,
		};
		let url = request_url(&info).unwrap();
		assert_eq!(url.host_str(), Some("lrclib.net"));
		let query: std::collections::BTreeMap<_, _> = url.query_pairs().into_owned().collect();
		assert_eq!(query["track_name"], "Midnight City");
		assert_eq!(query["artist_name"], "M83");
		assert_eq!(query["album_name"], "Hurry Up, We're Dreaming");
		assert_eq!(query["duration"], "243");
		// The same title on a different release is a different entry.
		let remaster = TrackInfo {
			album: "Hurry Up, We're Dreaming (Remastered)".into(),
			..info.clone()
		};
		assert_ne!(info.key(), remaster.key());
	}
}
