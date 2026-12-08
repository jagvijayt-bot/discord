//! Linked-account playback, independent of local game detection or Spotify IPC.
use client_core::auth::Failure;
use discord_protocol::spotify::Activity;
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// Largest artwork image decoded or fetched; anything bigger is dropped unread.
const MAX_ARTWORK_BYTES: usize = 2 * 1024 * 1024;
/// Longest artwork URL accepted from a local media session.
#[cfg(target_os = "macos")]
const MAX_ARTWORK_URL: usize = 512;

pub async fn run(
	api: Arc<discord_api::DiscordApi>,
	user: model::Id,
	mut presence: watch::Receiver<model::OwnPresence>,
	activity: watch::Sender<Option<Activity>>,
	ctx: eframe::egui::Context,
) {
	let Ok(mut playback) = discord_api::spotify::Playback::new() else {
		return;
	};
	loop {
		if api.stopped() {
			publish(&activity, None, &ctx);
			return;
		}
		if presence.borrow_and_update().status == model::PresenceStatus::Invisible {
			publish(&activity, None, &ctx);
			playback.clear_token();
			if presence.changed().await.is_err() {
				return;
			}
			continue;
		}
		// Let the next track arrive before replacing the current activity.
		// A zero timeout at track end used to cancel the poll and clear presence.
		let deadline = poll_timeout(remaining(&activity));
		let result = tokio::select! {
			biased;
			changed = presence.changed() => {
				if changed.is_err() { publish(&activity, None, &ctx); return; }
				continue;
			}
			result = tokio::time::timeout(deadline, playback.poll(&api, user)) => {
				result.unwrap_or(Err(Failure::Network))
			}
		};
		publish(&activity, result.ok().flatten(), &ctx);
		let delay = remaining(&activity).clamp(Duration::from_secs(1), Duration::from_secs(15));
		tokio::select! {
			changed = presence.changed() => {
				if changed.is_err() { publish(&activity, None, &ctx); return; }
			}
			_ = tokio::time::sleep(delay) => {}
		}
	}
}

fn remaining(activity: &watch::Sender<Option<Activity>>) -> Duration {
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.unwrap_or_default()
		.as_millis();
	activity
		.borrow()
		.as_ref()
		.and_then(|a| a.timestamps.end)
		.map_or(Duration::from_secs(30), |end| {
			Duration::from_millis(end.saturating_sub(now.min(u64::MAX as u128) as u64))
		})
}

fn publish(
	sender: &watch::Sender<Option<Activity>>,
	next: Option<Activity>,
	ctx: &eframe::egui::Context,
) {
	if sender.send_if_modified(|current| {
		if *current == next {
			return false;
		}
		*current = next;
		true
	}) {
		ctx.request_repaint();
	}
}

fn poll_timeout(remaining: Duration) -> Duration {
	remaining.clamp(Duration::from_secs(10), Duration::from_secs(30))
}

#[cfg(all(debug_assertions, feature = "demo"))]
pub fn debug_check() {
	for remaining in [
		Duration::ZERO,
		Duration::from_millis(1),
		Duration::from_secs(5),
	] {
		assert_eq!(poll_timeout(remaining), Duration::from_secs(10));
	}
	assert_eq!(
		poll_timeout(Duration::from_secs(90)),
		Duration::from_secs(30)
	);
}

// ============================================================================
// Dynamic Island Local Media Bridge (GSMTC on Windows, JXA on macOS, MPRIS/playerctl on Linux)
// ============================================================================

/// Zero-CPU-when-disabled background controller for the Spotify Dynamic Island plugin.
///
/// Spawns a local media worker only when the plugin is switched on and not running in `--demo`
/// mode. On Windows this uses WinRT Global System Media Transport Controls (GSMTC) via a hidden
/// PowerShell process (`CREATE_NO_WINDOW`) with zero API keys or OAuth required.
#[derive(Default)]
pub struct SpotifyBridge {
	worker: Option<RunningBridge>,
}

struct RunningBridge {
	alive: Arc<std::sync::atomic::AtomicBool>,
	updates: std::sync::mpsc::Receiver<Option<ui::SpotifyTrack>>,
	commands: std::sync::mpsc::Sender<ui::SpotifyCommand>,
}

impl SpotifyBridge {
	/// Synchronizes the background media bridge with the UI plugin switch and `--demo` mode.
	pub fn sync(
		&mut self,
		enabled: bool,
		demo_mode: bool,
		ctx: &eframe::egui::Context,
		state: &mut ui::SpotifyState,
		runtime: &tokio::runtime::Runtime,
	) {
		if !enabled {
			self.stop();
			state.demo_mode = false;
			state.connected = false;
			state.clear_track();
			return;
		}
		if demo_mode {
			self.stop();
			state.demo_mode = true;
			state.connected = true;
			return;
		}

		state.demo_mode = false;
		if self.worker.is_none() {
			self.start(ctx.clone(), runtime.handle().clone());
		}
		state.connected = self.worker.is_some();

		if let Some(worker) = &self.worker {
			let mut latest: Option<Option<ui::SpotifyTrack>> = None;
			while let Ok(update) = worker.updates.try_recv() {
				latest = Some(update);
			}
			if let Some(track) = latest {
				state.set_track(track);
			}
			self.flush_command(state);
		}
	}

	/// Immediately forwards any command emitted during this frame's UI render to the worker.
	pub fn flush_command(&self, state: &mut ui::SpotifyState) {
		if let Some(worker) = &self.worker
			&& let Some(cmd) = state.take_command()
		{
			let _ = worker.commands.send(cmd);
		}
	}

	fn start(&mut self, ctx: eframe::egui::Context, handle: tokio::runtime::Handle) {
		let alive = Arc::new(std::sync::atomic::AtomicBool::new(true));
		let (update_tx, update_rx) = std::sync::mpsc::channel();
		let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
		let worker_alive = alive.clone();
		let spawned = std::thread::Builder::new()
			.name("melon-spotify-bridge".to_owned())
			.spawn(move || {
				bridge_worker(worker_alive, update_tx, cmd_rx, ctx, handle);
			});
		if spawned.is_ok() {
			self.worker = Some(RunningBridge {
				alive,
				updates: update_rx,
				commands: cmd_tx,
			});
		}
	}

	pub fn stop(&mut self) {
		if let Some(worker) = self.worker.take() {
			worker
				.alive
				.store(false, std::sync::atomic::Ordering::Relaxed);
			// Dropping `commands` wakes the command forwarder and closes child stdin so
			// the background media helper exits cleanly without leaving orphan processes.
			drop(worker.commands);
		}
	}
}

impl Drop for SpotifyBridge {
	fn drop(&mut self) {
		self.stop();
	}
}

/// Checks whether metadata looks like a Spotify audio advertisement (ported from `Track.java`).
#[allow(dead_code)] // Windows and Linux bridges; the macOS path reads no ads.
fn looks_like_ad(id: &str, artist: &str, title: &str) -> bool {
	if id.starts_with("spotify:ad:") || id.contains("/ad/") {
		return true;
	}
	let a = artist.trim();
	let t = title.trim();
	let no_artist = a.is_empty() || a.eq_ignore_ascii_case("Spotify");
	no_artist
		&& (t.is_empty()
			|| t.eq_ignore_ascii_case("Advertisement")
			|| t.eq_ignore_ascii_case("Spotify")
			|| t.eq_ignore_ascii_case("Spotify Free")
			|| t.eq_ignore_ascii_case("Ad"))
}

/// Decodes raw PNG/JPEG/WebP artwork bytes into a bounded 128x128 RGBA `ColorImage`.
fn decode_artwork_bytes(bytes: &[u8]) -> Option<Arc<eframe::egui::ColorImage>> {
	if bytes.is_empty() || bytes.len() > MAX_ARTWORK_BYTES {
		return None;
	}
	let decoded = image::load_from_memory(bytes).ok()?;
	let resized = if decoded.width() > 128 || decoded.height() > 128 {
		decoded.thumbnail(128, 128)
	} else {
		decoded
	};
	let rgba = resized.to_rgba8();
	let size = [rgba.width() as usize, rgba.height() as usize];
	Some(Arc::new(eframe::egui::ColorImage::from_rgba_unmultiplied(
		size,
		rgba.as_raw(),
	)))
}

/// Tracks the last emitted snapshot so steady playback doesn't spam UI updates or repaints.
#[derive(Default)]
struct EmissionDeduper {
	last: Option<ui::SpotifyTrack>,
	last_artwork: Option<(String, u64, Arc<eframe::egui::ColorImage>)>,
	next_art_key: u64,
}

impl EmissionDeduper {
	fn resolve_artwork(
		&mut self,
		track_key: &str,
		thumb_bytes: Option<Vec<u8>>,
	) -> (Option<Arc<eframe::egui::ColorImage>>, u64) {
		if let Some(bytes) = thumb_bytes
			&& let Some(img) = decode_artwork_bytes(&bytes)
		{
			self.next_art_key = self.next_art_key.wrapping_add(1).max(1);
			let key = self.next_art_key;
			self.last_artwork = Some((track_key.to_owned(), key, img.clone()));
			return (Some(img), key);
		}
		if let Some((cached_track, key, img)) = &self.last_artwork
			&& cached_track == track_key
		{
			return (Some(img.clone()), *key);
		}
		(None, 0)
	}

	/// Returns `Some(track_opt)` only when something meaningful changed compared to the last
	/// emitted track (metadata, play state, artwork, or >1.2s position drift).
	fn accept(
		&mut self,
		next: Option<ui::SpotifyTrack>,
		now: std::time::Instant,
	) -> Option<Option<ui::SpotifyTrack>> {
		let changed = match (&self.last, &next) {
			(None, None) => false,
			(Some(_), None) | (None, Some(_)) => true,
			(Some(prev), Some(curr)) => {
				if prev.title != curr.title
					|| prev.artist != curr.artist
					|| prev.album != curr.album
					|| prev.playing != curr.playing
					|| prev.is_ad != curr.is_ad
					|| prev.duration_ms != curr.duration_ms
					|| prev.artwork_key != curr.artwork_key
				{
					true
				} else {
					let predicted = prev.interpolated_position_ms(now);
					predicted.abs_diff(curr.position_ms) > 1_200
				}
			}
		};
		if changed {
			self.last = next.clone();
			Some(next)
		} else {
			None
		}
	}
}

#[cfg(target_os = "windows")]
mod platform_bridge {
	use super::*;
	use std::{
		io::{BufRead, BufReader, Write},
		os::windows::process::CommandExt,
		process::{Command, Stdio},
		sync::atomic::{AtomicBool, Ordering},
		time::{Instant, SystemTime, UNIX_EPOCH},
	};

	const CREATE_NO_WINDOW: u32 = 0x0800_0000;

	/// Persistent Windows GSMTC session reader + instant stdin command dispatcher.
	///
	/// Mirrors `WindowsPlayer.java`'s exact WinRT `GlobalSystemMediaTransportControlsSessionManager`
	/// session selection (preferring playing `*Spotify*`, then any playing session, then paused
	/// `*Spotify*`, then current session) plus thumbnail extraction via `OpenReadAsync` ->
	/// `AsStreamForRead` -> base64 (emitted only when the track changes).
	pub(super) const WINDOWS_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
} | Select-Object -First 1
function Wait-Op($op, [Type]$type) {
  $task = $asTask.MakeGenericMethod($type).Invoke($null, @($op))
  $task.Wait(-1) | Out-Null
  $task.Result
}
[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime] | Out-Null
[Windows.Media.Playback.MediaPlaybackAutoRepeatMode, Windows.Media.Playback, ContentType = WindowsRuntime] | Out-Null
[Windows.Storage.Streams.IRandomAccessStreamWithContentType, Windows.Storage.Streams, ContentType = WindowsRuntime] | Out-Null
$asStream = [System.IO.WindowsRuntimeStreamExtensions].GetMethods() | Where-Object {
  $_.Name -eq 'AsStreamForRead' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IInputStream'
} | Select-Object -First 1
$manager = Wait-Op ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
function Pick-Session {
  $all = @($manager.GetSessions())
  $playing = @($all | Where-Object { try { $_.GetPlaybackInfo().PlaybackStatus -eq 'Playing' } catch { $false } })
  $pick = $playing | Where-Object { $_.SourceAppUserModelId -like '*Spotify*' } | Select-Object -First 1
  if ($pick) { return $pick }
  $pick = $playing | Select-Object -First 1
  if ($pick) { return $pick }
  $pick = $all | Where-Object { $_.SourceAppUserModelId -like '*Spotify*' } | Select-Object -First 1
  if ($pick) { return $pick }
  return $manager.GetCurrentSession()
}
function Read-Thumb($props) {
  if (-not $props.Thumbnail -or -not $asStream) { return $null }
  try {
    $rs = Wait-Op ($props.Thumbnail.OpenReadAsync()) ([Windows.Storage.Streams.IRandomAccessStreamWithContentType])
    if (-not $rs) { return $null }
    $ns = $asStream.Invoke($null, @($rs))
    $ms = New-Object System.IO.MemoryStream
    try {
      $ns.CopyTo($ms)
      if ($ms.Length -gt 0 -and $ms.Length -le 2097152) {
        return [Convert]::ToBase64String($ms.ToArray())
      }
    } finally {
      $ms.Dispose()
      $ns.Dispose()
    }
  } catch { }
  return $null
}
$lastThumbKey = ''
# Console.In.ReadLineAsync is synchronous on .NET Framework and would block until the app sends
# a command, so read stdin through a StreamReader, whose ReadLineAsync is really asynchronous.
$stdinReader = New-Object System.IO.StreamReader([Console]::OpenStandardInput())
$cmdTask = $stdinReader.ReadLineAsync()
while ($true) {
  $info = @{ state = 'none' }
  $isPlaying = $false
  try {
    $s = Pick-Session
    if ($s) {
      $props = Wait-Op ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
      $time = $s.GetTimelineProperties()
      $play = $s.GetPlaybackInfo()
      $isPlaying = $play.PlaybackStatus -eq 'Playing'
      $pos = [double]$time.Position.TotalMilliseconds
      $len = [double]$time.EndTime.TotalMilliseconds
      $stamp = 0
      try { $stamp = $time.LastUpdatedTime.ToUnixTimeMilliseconds() } catch { $stamp = 0 }
      if ($props.Title -or $isPlaying) {
        $trackKey = "$($props.Artist)|$($props.Title)|$($props.AlbumTitle)"
        $info = @{
          state = $(if ($isPlaying) { 'playing' } else { 'paused' })
          title = [string]$props.Title
          artist = [string]$props.Artist
          album = [string]$props.AlbumTitle
          length = $len
          position = $pos
          stamp = $stamp
        }
        if ($trackKey -ne $lastThumbKey) {
          $lastThumbKey = $trackKey
          $thumb = Read-Thumb $props
          if ($thumb) { $info.thumb = $thumb }
        }
      } else {
        $lastThumbKey = ''
      }
    } else {
      $lastThumbKey = ''
    }
  } catch {
    $info = @{ state = 'error' }
  }
  [Console]::Out.WriteLine(($info | ConvertTo-Json -Compress))
  [Console]::Out.Flush()
  $waitMs = if ($isPlaying) { 400 } else { 1000 }
  $slept = 0
  while ($slept -lt $waitMs) {
    if ($cmdTask.IsCompleted) {
      $line = $cmdTask.Result
      if ($null -eq $line) { exit 0 }
      try {
        $s = Pick-Session
        if ($s) {
          if ($line -eq 'TOGGLE') { Wait-Op ($s.TryTogglePlayPauseAsync()) ([bool]) | Out-Null }
          elseif ($line -eq 'NEXT') { Wait-Op ($s.TrySkipNextAsync()) ([bool]) | Out-Null }
          elseif ($line -eq 'PREV') { Wait-Op ($s.TrySkipPreviousAsync()) ([bool]) | Out-Null }
          elseif ($line.StartsWith('SEEK ')) {
            $ms = [long]$line.Substring(5)
            if ($ms -lt 0) { $ms = 0 }
            Wait-Op ($s.TryChangePlaybackPositionAsync([long]($ms * 10000))) ([bool]) | Out-Null
          }
          elseif ($line.StartsWith('SHUFFLE ')) {
            $on = ($line.Substring(8) -eq 'ON')
            Wait-Op ($s.TryChangeShuffleActiveAsync($on)) ([bool]) | Out-Null
          }
          elseif ($line.StartsWith('REPEAT ')) {
            $none = [Windows.Media.Playback.MediaPlaybackAutoRepeatMode]::None
            $list = [Windows.Media.Playback.MediaPlaybackAutoRepeatMode]::List
            $track = [Windows.Media.Playback.MediaPlaybackAutoRepeatMode]::Track
            $mode = $none
            if ($line.Substring(7) -eq 'ALL') { $mode = $list }
            elseif ($line.Substring(7) -eq 'ONE') { $mode = $track }
            Wait-Op ($s.TryChangeAutoRepeatModeAsync($mode)) ([bool]) | Out-Null
          }
        }
      } catch { }
      $cmdTask = $stdinReader.ReadLineAsync()
      break
    }
    Start-Sleep -Milliseconds 50
    $slept += 50
  }
}
"#;

	#[derive(serde::Deserialize)]
	struct WinPayload {
		state: String,
		#[serde(default)]
		title: String,
		#[serde(default)]
		artist: String,
		#[serde(default)]
		album: String,
		#[serde(default)]
		length: f64,
		#[serde(default)]
		position: f64,
		#[serde(default)]
		stamp: i64,
		#[serde(default)]
		thumb: Option<String>,
	}

	pub fn run(
		alive: Arc<AtomicBool>,
		updates: std::sync::mpsc::Sender<Option<ui::SpotifyTrack>>,
		mut commands: std::sync::mpsc::Receiver<ui::SpotifyCommand>,
		ctx: eframe::egui::Context,
		_handle: tokio::runtime::Handle,
	) {
		let encoded = encode_utf16le_base64(WINDOWS_SCRIPT);
		let mut deduper = EmissionDeduper::default();
		let mut backoff = Duration::from_secs(1);

		while alive.load(Ordering::Relaxed) {
			let spawned = Command::new("powershell.exe")
				.args([
					"-NoLogo",
					"-NoProfile",
					"-NonInteractive",
					"-ExecutionPolicy",
					"Bypass",
					"-EncodedCommand",
					encoded.as_str(),
				])
				.stdin(Stdio::piped())
				.stdout(Stdio::piped())
				.stderr(Stdio::null())
				.creation_flags(CREATE_NO_WINDOW)
				.spawn();

			let Ok(mut child) = spawned else {
				if sleep_interruptible(&alive, backoff) {
					break;
				}
				backoff = (backoff * 2).min(Duration::from_secs(15));
				continue;
			};

			let stdin = child.stdin.take();
			let stdout = child.stdout.take();
			let cmd_alive = alive.clone();
			let cmd_handle = stdin.map(|mut stdin| {
				std::thread::Builder::new()
					.name("melon-spotify-cmd".to_owned())
					.spawn(move || {
						while cmd_alive.load(Ordering::Relaxed) {
							match commands.recv_timeout(Duration::from_millis(120)) {
								Ok(cmd) => {
									let line = match cmd {
										ui::SpotifyCommand::TogglePlayPause => {
											"TOGGLE\n".to_owned()
										}
										ui::SpotifyCommand::Next => "NEXT\n".to_owned(),
										ui::SpotifyCommand::Previous => "PREV\n".to_owned(),
										ui::SpotifyCommand::Seek(ms) => format!("SEEK {ms}\n"),
										// GSMTC has no per-session volume; the slider stays local.
										ui::SpotifyCommand::SetVolume(_) => String::new(),
										ui::SpotifyCommand::SetShuffle(on) => {
											format!("SHUFFLE {}\n", if on { "ON" } else { "OFF" })
										}
										ui::SpotifyCommand::SetRepeat(mode) => format!(
											"REPEAT {}\n",
											match mode {
												ui::spotify_island::RepeatMode::Off => "OFF",
												ui::spotify_island::RepeatMode::All => "ALL",
												ui::spotify_island::RepeatMode::One => "ONE",
											}
										),
									};
									if line.is_empty() {
										continue;
									}
									if stdin.write_all(line.as_bytes()).is_err()
										|| stdin.flush().is_err()
									{
										break;
									}
								}
								Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
								Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
							}
						}
						// Dropping `stdin` closes the pipe, causing PowerShell to exit cleanly.
						drop(stdin);
						commands
					})
			});

			if let Some(stdout) = stdout {
				let reader = BufReader::new(stdout);
				for line in reader.lines() {
					if !alive.load(Ordering::Relaxed) {
						break;
					}
					let Ok(line) = line else {
						break;
					};
					let trimmed = line.trim();
					if trimmed.is_empty() {
						continue;
					}
					let Ok(payload) = serde_json::from_str::<WinPayload>(trimmed) else {
						continue;
					};
					backoff = Duration::from_secs(1);
					if payload.state == "error" {
						continue;
					}
					let now = Instant::now();
					let track = parse_windows_payload(payload, now, &mut deduper);
					if let Some(emitted) = deduper.accept(track, now) {
						let _ = updates.send(emitted);
						ctx.request_repaint();
					}
				}
			}

			let _ = child.kill();
			let _ = child.wait();

			// Reclaim the command receiver if we need to restart the helper after an error.
			let Some(Ok(handle)) = cmd_handle else {
				break;
			};
			let Ok(recovered_commands) = handle.join() else {
				break;
			};
			commands = recovered_commands;
			if !alive.load(Ordering::Relaxed) {
				break;
			}
			if sleep_interruptible(&alive, backoff) {
				break;
			}
			backoff = (backoff * 2).min(Duration::from_secs(15));
		}
	}

	fn parse_windows_payload(
		payload: WinPayload,
		now: Instant,
		deduper: &mut EmissionDeduper,
	) -> Option<ui::SpotifyTrack> {
		if payload.state == "none" {
			return None;
		}
		if looks_like_ad("", &payload.artist, &payload.title) {
			return Some(ui::SpotifyTrack {
				title: "Advertisement".to_owned(),
				artist: "Spotify".to_owned(),
				playing: true,
				is_ad: true,
				updated_at: Some(now),
				can_seek: false,
				..ui::SpotifyTrack::default()
			});
		}
		let playing = payload.state == "playing";
		let duration_ms = payload.length.max(0.0).round() as u64;
		let mut pos_ms = payload.position.max(0.0).round() as u64;
		if playing && payload.stamp > 0 {
			let wall_ms = SystemTime::now()
				.duration_since(UNIX_EPOCH)
				.unwrap_or_default()
				.as_millis() as i64;
			let age = wall_ms.saturating_sub(payload.stamp);
			if age > 0 && age < 6 * 3_600_000 {
				pos_ms = pos_ms.saturating_add(age as u64);
			}
		}
		if duration_ms > 0 {
			pos_ms = pos_ms.min(duration_ms);
		}
		let track_key = format!(
			"{}|{}",
			payload.artist.trim().to_lowercase(),
			payload.title.trim().to_lowercase()
		);
		let thumb_bytes = payload.thumb.as_deref().and_then(decode_base64);
		let (artwork, artwork_key) = deduper.resolve_artwork(&track_key, thumb_bytes);
		Some(ui::SpotifyTrack {
			title: payload.title,
			artist: payload.artist,
			album: payload.album,
			duration_ms,
			position_ms: pos_ms,
			playing,
			is_ad: false,
			updated_at: Some(now),
			artwork,
			artwork_key,
			can_seek: duration_ms > 0,
		})
	}
}

#[cfg(target_os = "macos")]
mod platform_bridge {
	use super::*;
	use std::{
		process::{Command, Stdio},
		sync::atomic::{AtomicBool, Ordering},
		time::Instant,
	};

	const POLL_JXA: &str = r#"
const apps = ['Spotify', 'Music'];
let out = { state: 'none' };
for (const n of apps) {
  try {
    const a = Application(n);
    if (!a.running()) continue;
    const st = String(a.playerState());
    if (st === 'stopped') continue;
    const t = a.currentTrack;
    const dur = Number(t.duration()) || 0;
    let art = '';
    if (n === 'Spotify') {
      try { art = String(t.artworkUrl() || ''); } catch (e) { art = ''; }
    }
    out = {
      state: st,
      title: String(t.name() || ''),
      artist: String(t.artist() || ''),
      album: String(t.album() || ''),
      length: n === 'Music' ? dur * 1000 : dur,
      position: (Number(a.playerPosition()) || 0) * 1000,
      art: art
    };
    if (st === 'playing') break;
  } catch (e) {}
}
JSON.stringify(out);
"#;

	#[derive(serde::Deserialize)]
	struct MacPayload {
		state: String,
		#[serde(default)]
		title: String,
		#[serde(default)]
		artist: String,
		#[serde(default)]
		album: String,
		#[serde(default)]
		length: f64,
		#[serde(default)]
		position: f64,
		#[serde(default)]
		art: String,
	}

	/// Artwork hosts Spotify's own media sessions point at. A session can name any host, so a URL
	/// is fetched only on an exact match.
	const ARTWORK_HOSTS: [&str; 4] = [
		"i.scdn.co",
		"mosaic.scdn.co",
		"image-cdn-ak.spotifycdn.com",
		"image-cdn-fa.spotifycdn.com",
	];
	const ARTWORK_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
	const ARTWORK_TIMEOUT: Duration = Duration::from_secs(8);

	fn artwork_client() -> Option<wreq::Client> {
		static CLIENT: std::sync::OnceLock<Option<wreq::Client>> = std::sync::OnceLock::new();
		CLIENT
			.get_or_init(|| {
				wreq::Client::builder()
					.https_only(true)
					.redirect(wreq::redirect::Policy::none())
					.retry(wreq::retry::Policy::never())
					.no_gzip()
					.connect_timeout(ARTWORK_CONNECT_TIMEOUT)
					.timeout(ARTWORK_TIMEOUT)
					.build()
					.ok()
			})
			.clone()
	}

	/// Whether `raw` is an HTTPS URL on an allowlisted artwork host, within the length bound.
	pub(super) fn is_allowed_artwork_url(raw: &str) -> bool {
		if raw.is_empty() || raw.len() > MAX_ARTWORK_URL {
			return false;
		}
		url::Url::parse(raw).is_ok_and(|url| {
			url.scheme() == "https"
				&& url.username().is_empty()
				&& url.password().is_none()
				&& url.port_or_known_default() == Some(443)
				&& url
					.host_str()
					.is_some_and(|host| ARTWORK_HOSTS.contains(&host))
		})
	}

	/// Fetches one allowlisted artwork image. Redirects are refused and the body is never read
	/// past `MAX_ARTWORK_BYTES`.
	async fn fetch_artwork(url: String) -> Option<Vec<u8>> {
		if !is_allowed_artwork_url(&url) {
			return None;
		}
		let client = artwork_client()?;
		let response = client.get(url.as_str()).send().await.ok()?;
		if response.status() != wreq::StatusCode::OK
			|| response
				.content_length()
				.is_some_and(|length| length > MAX_ARTWORK_BYTES as u64)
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
			if chunk.len() > MAX_ARTWORK_BYTES - bytes.len() {
				return None;
			}
			bytes.extend_from_slice(&chunk);
		}
		Some(bytes)
	}

	pub fn run(
		alive: Arc<AtomicBool>,
		updates: std::sync::mpsc::Sender<Option<ui::SpotifyTrack>>,
		commands: std::sync::mpsc::Receiver<ui::SpotifyCommand>,
		ctx: eframe::egui::Context,
		handle: tokio::runtime::Handle,
	) {
		let mut deduper = EmissionDeduper::default();
		// One finished image plus one in flight: a slow fetch can never build a backlog while
		// polling and commands keep running on this thread.
		let (art_tx, art_rx) = std::sync::mpsc::sync_channel::<(String, Option<Vec<u8>>)>(2);
		let mut art_requested: Option<String> = None;
		let mut art_pending = false;
		let mut current: Option<(String, ui::SpotifyTrack)> = None;
		while alive.load(Ordering::Relaxed) {
			while let Ok(cmd) = commands.try_recv() {
				send_command(cmd);
			}
			// Artwork arrives on the runtime; showing it never waits for the next poll.
			let mut arrived = false;
			while let Ok((key, bytes)) = art_rx.try_recv() {
				if art_requested.as_deref() == Some(key.as_str()) {
					art_pending = false;
				}
				if let Some((track_key, track)) = current.as_mut()
					&& *track_key == key
				{
					let (artwork, artwork_key) = deduper.resolve_artwork(&key, bytes);
					track.artwork = artwork;
					track.artwork_key = artwork_key;
					arrived = true;
				}
			}
			if arrived
				&& let Some((_, track)) = &current
				&& let Some(emitted) = deduper.accept(Some(track.clone()), Instant::now())
			{
				let _ = updates.send(emitted);
				ctx.request_repaint();
			}
			let output = Command::new("osascript")
				.args(["-l", "JavaScript", "-e", POLL_JXA])
				.stdin(Stdio::null())
				.stderr(Stdio::null())
				.output();
			let mut playing = false;
			if let Ok(out) = output
				&& out.status.success()
				&& let Ok(text) = String::from_utf8(out.stdout)
				&& let Ok(p) = serde_json::from_str::<MacPayload>(text.trim())
			{
				let now = Instant::now();
				let polled = if p.state == "none" || p.title.trim().is_empty() {
					None
				} else {
					playing = p.state == "playing";
					let duration_ms = p.length.max(0.0).round() as u64;
					let position_ms =
						(p.position.max(0.0).round() as u64).min(duration_ms.max(u64::MAX / 2));
					let key = format!(
						"{}|{}",
						p.artist.trim().to_lowercase(),
						p.title.trim().to_lowercase()
					);
					let (artwork, artwork_key) = deduper.resolve_artwork(&key, None);
					let art = p.art;
					// One fetch per track key, off this thread, so a wild session URL cannot
					// stall playback updates.
					if art_requested.as_deref() != Some(key.as_str()) {
						art_requested = Some(key.clone());
						art_pending = !art.is_empty();
						if art_pending {
							let sent = key.clone();
							let tx = art_tx.clone();
							handle.spawn(async move {
								let bytes = fetch_artwork(art).await;
								// Never wait on the bounded channel: a stale image is dropped and
								// the track key decides whether the next one is shown.
								let _ = tx.try_send((sent, bytes));
							});
						}
					}
					Some((
						key,
						ui::SpotifyTrack {
							title: p.title,
							artist: p.artist,
							album: p.album,
							duration_ms,
							position_ms,
							playing,
							is_ad: false,
							updated_at: Some(now),
							artwork,
							artwork_key,
							can_seek: duration_ms > 0,
						},
					))
				};
				if let Some(emitted) =
					deduper.accept(polled.as_ref().map(|(_, track)| track.clone()), now)
				{
					let _ = updates.send(emitted);
					ctx.request_repaint();
				}
				current = polled;
				if current.is_none() {
					art_pending = false;
				}
			}
			let wait = if playing || art_pending {
				Duration::from_millis(500)
			} else {
				Duration::from_millis(1000)
			};
			if sleep_interruptible(&alive, wait) {
				break;
			}
		}
	}

	fn send_command(cmd: ui::SpotifyCommand) {
		let action = match cmd {
			ui::SpotifyCommand::TogglePlayPause => "pick.playpause();".to_owned(),
			ui::SpotifyCommand::Next => "pick.nextTrack();".to_owned(),
			ui::SpotifyCommand::Previous => "pick.previousTrack();".to_owned(),
			ui::SpotifyCommand::Seek(ms) => {
				format!("pick.playerPosition = {:.2};", ms as f64 / 1000.0)
			}
			// Spotify's dictionary reads `sound volume` as a whole percentage.
			ui::SpotifyCommand::SetVolume(percent) => {
				format!("pick.soundVolume = {};", percent.min(100))
			}
			ui::SpotifyCommand::SetShuffle(on) => format!("pick.shuffleEnabled = {on};"),
			ui::SpotifyCommand::SetRepeat(mode) => {
				let on = !matches!(mode, ui::spotify_island::RepeatMode::Off);
				// Spotify's dictionary uses `repeating`; Music.app spells it `repeatingEnabled`.
				format!(
					"try {{ pick.repeating = {on}; }} catch (e) {{ try {{ pick.repeatingEnabled = {on}; }} catch (e2) {{}} }}"
				)
			}
		};
		let script = format!(
			"let pick = null; for (const n of ['Spotify', 'Music']) {{ try {{ const a = Application(n); if (!a.running()) continue; const s = String(a.playerState()); if (s === 'playing') {{ pick = a; break; }} if (s !== 'stopped' && !pick) pick = a; }} catch (e) {{}} }} if (pick) {{ try {{ {action} }} catch (e) {{}} }}"
		);
		let _ = Command::new("osascript")
			.args(["-l", "JavaScript", "-e", script.as_str()])
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status();
	}
}

#[cfg(target_os = "linux")]
mod platform_bridge {
	use super::*;
	use std::{
		process::{Command, Stdio},
		sync::atomic::{AtomicBool, Ordering},
		time::Instant,
	};

	pub fn run(
		alive: Arc<AtomicBool>,
		updates: std::sync::mpsc::Sender<Option<ui::SpotifyTrack>>,
		commands: std::sync::mpsc::Receiver<ui::SpotifyCommand>,
		ctx: eframe::egui::Context,
		_handle: tokio::runtime::Handle,
	) {
		let mut deduper = EmissionDeduper::default();
		while alive.load(Ordering::Relaxed) {
			while let Ok(cmd) = commands.try_recv() {
				send_command(cmd);
			}
			let output = Command::new("playerctl")
				.args([
					"-p",
					"spotify,%any",
					"metadata",
					"--format",
					"{{status}}\x1f{{artist}}\x1f{{title}}\x1f{{album}}\x1f{{mpris:length}}\x1f{{position}}\x1f{{mpris:artUrl}}\x1f{{mpris:trackid}}",
				])
				.stdin(Stdio::null())
				.stderr(Stdio::null())
				.output();
			let mut playing = false;
			let now = Instant::now();
			let track = match output {
				Ok(out) if out.status.success() => {
					let text = String::from_utf8_lossy(&out.stdout);
					let fields: Vec<&str> = text.trim().split('\x1f').collect();
					if fields.len() >= 6 && !fields[2].trim().is_empty() {
						let status = fields[0];
						let artist = fields[1];
						let title = fields[2];
						let album = fields[3];
						let duration_ms = fields[4].trim().parse::<u64>().unwrap_or(0) / 1_000;
						let position_ms = fields[5].trim().parse::<u64>().unwrap_or(0) / 1_000;
						let art_url = fields.get(6).copied().unwrap_or("");
						let track_id = fields.get(7).copied().unwrap_or("");
						if looks_like_ad(track_id, artist, title) {
							playing = true;
							Some(ui::SpotifyTrack {
								title: "Advertisement".to_owned(),
								artist: "Spotify".to_owned(),
								playing: true,
								is_ad: true,
								updated_at: Some(now),
								can_seek: false,
								..ui::SpotifyTrack::default()
							})
						} else {
							playing = status.eq_ignore_ascii_case("Playing");
							let track_key = format!(
								"{}|{}",
								artist.trim().to_lowercase(),
								title.trim().to_lowercase()
							);
							let file_bytes = art_url
								.strip_prefix("file://")
								.and_then(|path| std::fs::read(path).ok());
							let (artwork, artwork_key) =
								deduper.resolve_artwork(&track_key, file_bytes);
							Some(ui::SpotifyTrack {
								title: title.to_owned(),
								artist: artist.to_owned(),
								album: album.to_owned(),
								duration_ms,
								position_ms: if duration_ms > 0 {
									position_ms.min(duration_ms)
								} else {
									position_ms
								},
								playing,
								is_ad: false,
								updated_at: Some(now),
								artwork,
								artwork_key,
								can_seek: duration_ms > 0,
							})
						}
					} else {
						None
					}
				}
				_ => None,
			};
			if let Some(emitted) = deduper.accept(track, now) {
				let _ = updates.send(emitted);
				ctx.request_repaint();
			}
			let wait = if playing {
				Duration::from_millis(500)
			} else {
				Duration::from_millis(1000)
			};
			if sleep_interruptible(&alive, wait) {
				break;
			}
		}
	}

	fn send_command(cmd: ui::SpotifyCommand) {
		let args: Vec<String> = match cmd {
			ui::SpotifyCommand::TogglePlayPause => {
				vec!["-p".into(), "spotify,%any".into(), "play-pause".into()]
			}
			ui::SpotifyCommand::Next => vec!["-p".into(), "spotify,%any".into(), "next".into()],
			ui::SpotifyCommand::Previous => {
				vec!["-p".into(), "spotify,%any".into(), "previous".into()]
			}
			ui::SpotifyCommand::Seek(ms) => vec![
				"-p".into(),
				"spotify,%any".into(),
				"position".into(),
				format!("{:.2}", ms as f64 / 1000.0),
			],
			ui::SpotifyCommand::SetVolume(percent) => vec![
				"-p".into(),
				"spotify,%any".into(),
				"volume".into(),
				format!("{:.2}", f64::from(percent.min(100)) / 100.0),
			],
			ui::SpotifyCommand::SetShuffle(on) => vec![
				"-p".into(),
				"spotify,%any".into(),
				"shuffle".into(),
				if on { "on" } else { "off" }.into(),
			],
			ui::SpotifyCommand::SetRepeat(mode) => vec![
				"-p".into(),
				"spotify,%any".into(),
				"loop".into(),
				match mode {
					ui::spotify_island::RepeatMode::Off => "None",
					ui::spotify_island::RepeatMode::All => "Playlist",
					ui::spotify_island::RepeatMode::One => "Track",
				}
				.into(),
			],
		};
		let _ = Command::new("playerctl")
			.args(&args)
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status();
	}
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod platform_bridge {
	use super::*;
	use std::sync::atomic::AtomicBool;

	pub fn run(
		_alive: Arc<AtomicBool>,
		_updates: std::sync::mpsc::Sender<Option<ui::SpotifyTrack>>,
		_commands: std::sync::mpsc::Receiver<ui::SpotifyCommand>,
		_ctx: eframe::egui::Context,
		_handle: tokio::runtime::Handle,
	) {
	}
}

fn bridge_worker(
	alive: Arc<std::sync::atomic::AtomicBool>,
	updates: std::sync::mpsc::Sender<Option<ui::SpotifyTrack>>,
	commands: std::sync::mpsc::Receiver<ui::SpotifyCommand>,
	ctx: eframe::egui::Context,
	handle: tokio::runtime::Handle,
) {
	platform_bridge::run(alive, updates, commands, ctx, handle);
}

fn sleep_interruptible(alive: &std::sync::atomic::AtomicBool, total: Duration) -> bool {
	let step = Duration::from_millis(50);
	let mut elapsed = Duration::ZERO;
	while elapsed < total {
		if !alive.load(std::sync::atomic::Ordering::Relaxed) {
			return true;
		}
		let chunk = (total - elapsed).min(step);
		std::thread::sleep(chunk);
		elapsed += chunk;
	}
	!alive.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(any(test, target_os = "windows"))]
fn encode_utf16le_base64(text: &str) -> String {
	let mut bytes = Vec::with_capacity(text.len() * 2);
	for unit in text.encode_utf16() {
		bytes.extend_from_slice(&unit.to_le_bytes());
	}
	encode_base64(&bytes)
}

#[cfg(any(test, target_os = "windows"))]
fn encode_base64(input: &[u8]) -> String {
	const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
	for chunk in input.chunks(3) {
		let b0 = u32::from(chunk[0]);
		let b1 = chunk.get(1).copied().map_or(0, u32::from);
		let b2 = chunk.get(2).copied().map_or(0, u32::from);
		let triple = (b0 << 16) | (b1 << 8) | b2;
		out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
		out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
		if chunk.len() > 1 {
			out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
		} else {
			out.push('=');
		}
		if chunk.len() > 2 {
			out.push(TABLE[(triple & 0x3F) as usize] as char);
		} else {
			out.push('=');
		}
	}
	out
}

#[cfg(any(test, target_os = "windows"))]
fn decode_base64(input: &str) -> Option<Vec<u8>> {
	fn val(b: u8) -> Option<u8> {
		match b {
			b'A'..=b'Z' => Some(b - b'A'),
			b'a'..=b'z' => Some(b - b'a' + 26),
			b'0'..=b'9' => Some(b - b'0' + 52),
			b'+' => Some(62),
			b'/' => Some(63),
			_ => None,
		}
	}
	let cleaned: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
	if cleaned.is_empty() || !cleaned.len().is_multiple_of(4) {
		return None;
	}
	let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
	for chunk in cleaned.as_chunks::<4>().0 {
		let a = val(chunk[0])?;
		let b = val(chunk[1])?;
		out.push((a << 2) | (b >> 4));
		if chunk[2] != b'=' {
			let c = val(chunk[2])?;
			out.push((b << 4) | (c >> 2));
			if chunk[3] != b'=' {
				let d = val(chunk[3])?;
				out.push((c << 6) | d);
			}
		}
	}
	Some(out)
}

#[cfg(test)]
mod bridge_tests {
	use super::*;

	// Regression (1.0.0): Console.In.ReadLineAsync blocks on Windows PowerShell 5.1, so the
	// helper printed nothing while the app held stdin open and the island never appeared.
	#[cfg(target_os = "windows")]
	#[test]
	fn windows_bridge_does_not_block_on_console_stdin() {
		assert!(!platform_bridge::WINDOWS_SCRIPT.contains("[Console]::In."));
		assert!(platform_bridge::WINDOWS_SCRIPT.contains("OpenStandardInput()"));
	}

	#[test]
	fn base64_roundtrips_binary_and_utf16le() {
		for sample in [&b""[..], b"a", b"ab", b"abc", b"Melon Spotify GSMTC!"] {
			let encoded = encode_base64(sample);
			if sample.is_empty() {
				assert!(encoded.is_empty());
			} else {
				assert_eq!(decode_base64(&encoded).as_deref(), Some(sample));
			}
		}
		let enc = encode_utf16le_base64("hi");
		assert_eq!(
			decode_base64(&enc).as_deref(),
			Some(&[b'h', 0, b'i', 0][..])
		);
	}

	#[test]
	fn ad_detection_matches_spotify_patterns() {
		assert!(looks_like_ad("spotify:ad:123", "Some Brand", "Buy Now"));
		assert!(looks_like_ad("", "Spotify", "Advertisement"));
		assert!(looks_like_ad("", "", "Spotify Free"));
		assert!(!looks_like_ad("spotify:track:1", "M83", "Midnight City"));
	}

	#[test]
	fn emission_deduper_suppresses_steady_playback_and_emits_on_change() {
		let now = std::time::Instant::now();
		let track = |playing: bool, position_ms: u64| ui::SpotifyTrack {
			title: "Midnight City".into(),
			artist: "M83".into(),
			duration_ms: 243_000,
			position_ms,
			playing,
			updated_at: Some(now),
			..ui::SpotifyTrack::default()
		};
		let mut deduper = EmissionDeduper::default();
		assert!(deduper.accept(Some(track(true, 10_000)), now).is_some());
		// Position drift below the resync threshold must not wake the UI every poll.
		assert!(deduper.accept(Some(track(true, 10_400)), now).is_none());
		// Play/pause, a track change or losing the session all change the island.
		assert!(deduper.accept(Some(track(false, 10_400)), now).is_some());
		assert!(deduper.accept(None, now).is_some());
	}

	#[cfg(target_os = "macos")]
	#[test]
	fn artwork_urls_must_be_https_on_an_allowlisted_host() {
		assert!(platform_bridge::is_allowed_artwork_url(
			"https://i.scdn.co/image/abc"
		));
		assert!(platform_bridge::is_allowed_artwork_url(
			"https://image-cdn-ak.spotifycdn.com/image/abc"
		));
		assert!(!platform_bridge::is_allowed_artwork_url(
			"http://i.scdn.co/image/abc"
		));
		assert!(!platform_bridge::is_allowed_artwork_url(
			"https://evil.example/i.scdn.co/image/abc"
		));
		assert!(!platform_bridge::is_allowed_artwork_url(
			"https://i.scdn.co.evil.example/image/abc"
		));
		let oversized = format!("https://i.scdn.co/{}", "a".repeat(MAX_ARTWORK_URL));
		assert!(!platform_bridge::is_allowed_artwork_url(&oversized));
	}
}
