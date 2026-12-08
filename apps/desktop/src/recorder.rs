//! Voice message recording: microphone capture, Opus encoding and an RFC 7845 Ogg muxer.
//!
//! The audio callback only converts to mono, resamples to 48 kHz and moves samples through a
//! lock-free ring buffer. Opus, the waveform and the Ogg container are built on a dedicated
//! encoder thread, so no allocation or encoding ever runs inside the callback.
#![forbid(unsafe_code)]

use cpal::{
	FromSample, SampleFormat,
	traits::{DeviceTrait, HostTrait, StreamTrait},
};
use model::Id;
use opus2::{Application, Bitrate, Channels, Encoder, Signal};
use std::{
	sync::{
		Arc,
		atomic::{AtomicBool, AtomicU32, Ordering},
		mpsc::{Receiver, TryRecvError},
	},
	time::{Duration, Instant},
};

/// Voice messages are mono 48 kHz Opus, like Discord's own player expects.
const SAMPLE_RATE: u32 = 48_000;
/// One 20 ms Opus frame at 48 kHz.
const FRAME_SAMPLES: usize = 960;
/// Samples the ring holds between the callback and the encoder thread: one second.
const RING_SAMPLES: usize = SAMPLE_RATE as usize;
/// RFC 7845 asks decoders to discard the encoder's 6.5 ms of leading silence.
const PRE_SKIP: u16 = 312;
/// Stream serial; any constant works, this one spells "MELO".
const SERIAL: u32 = 0x4d45_4c4f;
const MAX_SECONDS: u64 = 600;
const MAX_SAMPLES: u64 = SAMPLE_RATE as u64 * MAX_SECONDS;
const MAX_ENCODED_BYTES: usize = 8 * 1024 * 1024;
const WAVEFORM_BUCKETS: usize = 256;
const MAX_LACING: usize = 255;
/// A 20 ms Opus packet is at most 1,275 bytes; leave headroom.
const PACKET_BYTES: usize = 4_000;
/// How long the encoder thread sleeps when the ring is empty.
const ENCODER_IDLE: Duration = Duration::from_millis(4);
/// How quickly the live level falls back towards silence.
const LEVEL_DECAY: f32 = 0.72;
/// Upper bound on finalizing after the microphone closes.
const FINISH_TIMEOUT: Duration = Duration::from_secs(5);

/// A finished voice message, ready to upload as `voice-message.ogg`.
pub struct RecordedVoice {
	/// The channel the recording started in.
	pub channel: Id,
	/// A complete Ogg/Opus stream.
	pub ogg_bytes: Vec<u8>,
	pub duration: Duration,
	/// 256 normalized peak buckets, as Discord renders them on the message.
	pub waveform: Vec<u8>,
}

/// Everything the encoder thread produces for one take.
#[derive(Default)]
struct Encoded {
	packets: Vec<Vec<u8>>,
	samples: u64,
	peaks: Vec<u8>,
}

/// One microphone recording at a time.
#[derive(Default)]
pub struct VoiceRecorder {
	session: Option<Session>,
}

struct Session {
	channel: Id,
	started_at: Instant,
	level: Arc<AtomicU32>,
	stop: Arc<AtomicBool>,
	/// Dropping the stream closes the device and along with it the sample producer.
	stream: Option<cpal::Stream>,
	result: Receiver<Encoded>,
	thread: Option<std::thread::JoinHandle<()>>,
}

impl VoiceRecorder {
	pub fn new() -> Self {
		Self::default()
	}

	/// Start capturing `channel` from the default input device.
	pub fn start(&mut self, channel: Id, ctx: eframe::egui::Context) -> Result<(), String> {
		self.cancel();
		// Recording is user-started and has no call gate to cancel against, so the system
		// microphone permission is requested directly before the device is opened.
		discord_voice::audio::authorize_recording()?;
		let host = cpal::default_host();
		let device = host
			.default_input_device()
			.ok_or_else(|| "No microphone is available".to_owned())?;
		let supported = device
			.default_input_config()
			.map_err(|_| "The microphone's format is unavailable".to_owned())?;
		let format = supported.sample_format();
		let config = supported.config();
		let rate = config.sample_rate;
		let channels = usize::from(config.channels);
		if channels == 0 || channels > 8 || !(8_000..=192_000).contains(&rate) {
			return Err("The microphone uses an unsupported format".to_owned());
		}
		let (producer, consumer) = rtrb::RingBuffer::new(RING_SAMPLES);
		let stop = Arc::new(AtomicBool::new(false));
		let level = Arc::new(AtomicU32::new(0.0f32.to_bits()));
		let (sender, result) = std::sync::mpsc::channel();
		let encoder_stop = stop.clone();
		let thread = std::thread::Builder::new()
			.name("serein-voice-recorder".into())
			.spawn(move || {
				let _ = sender.send(encode(consumer, &encoder_stop));
				// Let the UI finalize from its next frame, without another user action.
				ctx.request_repaint();
			})
			.map_err(|_| "Could not start the voice recorder".to_owned())?;
		let capture = Capture::new(channels, rate, producer, stop.clone(), level.clone());
		let stream = match capture_format(format, &device, &config, capture) {
			Ok(stream) => stream,
			Err(error) => {
				stop.store(true, Ordering::Release);
				let _ = thread.join();
				return Err(error);
			}
		};
		if stream.play().is_err() {
			stop.store(true, Ordering::Release);
			drop(stream);
			let _ = thread.join();
			return Err(
				"Could not start the microphone; check system microphone permission".to_owned(),
			);
		}
		self.session = Some(Session {
			channel,
			started_at: Instant::now(),
			level,
			stop,
			stream: Some(stream),
			result,
			thread: Some(thread),
		});
		Ok(())
	}

	/// Discard the take in progress.
	pub fn cancel(&mut self) {
		if let Some(session) = self.session.take() {
			session.shutdown();
		}
	}

	/// Stop the device and mux what was captured; `None` when nothing audible arrived.
	pub fn finish(&mut self) -> Option<RecordedVoice> {
		self.session.take()?.finish()
	}

	/// The channel, start time and a live 0..=1 input level while recording.
	pub fn status(&self) -> Option<(Id, Instant, f32)> {
		let session = self.session.as_ref()?;
		let level = f32::from_bits(session.level.load(Ordering::Relaxed));
		Some((session.channel, session.started_at, level.clamp(0.0, 1.0)))
	}

	/// Finalize a take that stopped on its own: the duration cap or the encoder's bounds.
	pub fn poll_auto_finish(&mut self) -> Option<RecordedVoice> {
		let (timed_out, received) = {
			let session = self.session.as_ref()?;
			(
				session.started_at.elapsed() >= Duration::from_secs(MAX_SECONDS),
				session.result.try_recv(),
			)
		};
		match received {
			Ok(encoded) => self.session.take()?.complete(encoded),
			Err(TryRecvError::Empty) if timed_out => self.finish(),
			Err(TryRecvError::Empty) => None,
			_ => {
				// The encoder thread exited without a take; nothing more will arrive.
				self.cancel();
				None
			}
		}
	}
}

impl Drop for VoiceRecorder {
	fn drop(&mut self) {
		self.cancel();
	}
}

impl Session {
	fn shutdown(mut self) {
		self.stop.store(true, Ordering::Release);
		self.stream = None;
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
	}

	fn finish(mut self) -> Option<RecordedVoice> {
		self.stop.store(true, Ordering::Release);
		self.stream = None;
		let encoded = self.result.recv_timeout(FINISH_TIMEOUT).ok();
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
		self.voice(encoded?)
	}

	fn complete(mut self, encoded: Encoded) -> Option<RecordedVoice> {
		self.stop.store(true, Ordering::Release);
		self.stream = None;
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
		self.voice(encoded)
	}

	fn voice(self, encoded: Encoded) -> Option<RecordedVoice> {
		if encoded.packets.is_empty() || encoded.samples == 0 {
			return None;
		}
		Some(RecordedVoice {
			channel: self.channel,
			ogg_bytes: mux_ogg_opus(&encoded.packets, encoded.samples),
			duration: Duration::from_secs_f64(encoded.samples as f64 / f64::from(SAMPLE_RATE)),
			waveform: waveform(&encoded.peaks),
		})
	}
}

/// Open the input stream for the format the device reports; only these three are common and
/// conversion to `f32` is exact for all of them.
fn capture_format(
	format: SampleFormat,
	device: &cpal::Device,
	config: &cpal::StreamConfig,
	capture: Capture,
) -> Result<cpal::Stream, String> {
	match format {
		SampleFormat::F32 => capture_stream::<f32>(device, config, capture),
		SampleFormat::I16 => capture_stream::<i16>(device, config, capture),
		SampleFormat::U16 => capture_stream::<u16>(device, config, capture),
		_ => Err("The microphone's sample format is not supported".to_owned()),
	}
}

fn capture_stream<T>(
	device: &cpal::Device,
	config: &cpal::StreamConfig,
	mut capture: Capture,
) -> Result<cpal::Stream, String>
where
	T: cpal::SizedSample,
	f32: FromSample<T>,
{
	let failure = capture.stop.clone();
	device
		.build_input_stream(
			*config,
			move |data: &[T], _: &cpal::InputCallbackInfo| capture.process(data),
			move |_error: cpal::Error| {
				// A callback error is the backend giving up on the device; finalize the take.
				failure.store(true, Ordering::Release);
			},
			None,
		)
		.map_err(|_| "Could not open the microphone; check system microphone permission".to_owned())
}

/// Capture side of one take: the device's channel count, the resampler and the ring shared
/// with the encoder thread.
struct Capture {
	channels: usize,
	resampler: Resampler,
	producer: rtrb::Producer<f32>,
	stop: Arc<AtomicBool>,
	level: Arc<AtomicU32>,
}

impl Capture {
	fn new(
		channels: usize,
		rate: u32,
		producer: rtrb::Producer<f32>,
		stop: Arc<AtomicBool>,
		level: Arc<AtomicU32>,
	) -> Self {
		Self {
			channels,
			resampler: Resampler::new(rate),
			producer,
			stop,
			level,
		}
	}

	/// Mix an interleaved callback buffer down to mono and queue it at 48 kHz. Runs on the audio
	/// thread: no allocation, no locks, no encoding.
	fn process<T>(&mut self, data: &[T])
	where
		T: cpal::SizedSample,
		f32: FromSample<T>,
	{
		if self.stop.load(Ordering::Relaxed) || self.channels == 0 {
			return;
		}
		let mut peak = 0.0f32;
		for frame in data.chunks_exact(self.channels) {
			let mono = frame
				.iter()
				.map(|sample| sample.to_sample::<f32>())
				.sum::<f32>()
				/ self.channels as f32;
			let mono = if mono.is_finite() {
				mono.clamp(-1.0, 1.0)
			} else {
				0.0
			};
			peak = peak.max(mono.abs());
			self.resampler.push(mono, &mut self.producer);
		}
		let decayed = f32::from_bits(self.level.load(Ordering::Relaxed)) * LEVEL_DECAY;
		self.level.store(
			peak.max(decayed).clamp(0.0, 1.0).to_bits(),
			Ordering::Relaxed,
		);
	}
}

/// Linear resampler from the device rate to 48 kHz. Frames are dropped once the ring is full.
struct Resampler {
	step: f64,
	phase: f64,
	previous: f32,
}

impl Resampler {
	fn new(input_rate: u32) -> Self {
		Self {
			step: f64::from(input_rate) / f64::from(SAMPLE_RATE),
			// Start at the end of the first interval so the first sample only seeds `previous`.
			phase: 1.0,
			previous: 0.0,
		}
	}

	fn push(&mut self, sample: f32, out: &mut rtrb::Producer<f32>) {
		while self.phase < 1.0 {
			let value = self.previous + (sample - self.previous) * self.phase as f32;
			let _ = out.push(value);
			self.phase += self.step;
		}
		self.phase -= 1.0;
		self.previous = sample;
	}
}

/// Encode 20 ms mono frames until the device closes or a bound is reached.
fn encode(mut consumer: rtrb::Consumer<f32>, stop: &AtomicBool) -> Encoded {
	let Ok(mut encoder) = Encoder::new(SAMPLE_RATE, Channels::Mono, Application::Voip) else {
		return Encoded::default();
	};
	let _ = encoder.set_bitrate(Bitrate::Bits(32_000));
	let _ = encoder.set_vbr(true);
	let _ = encoder.set_signal(Signal::Voice);
	let mut encoded = Encoded::default();
	let mut frame = [0.0f32; FRAME_SAMPLES];
	let mut packet = [0u8; PACKET_BYTES];
	let mut filled = 0;
	let mut bytes = 0;
	loop {
		while filled < FRAME_SAMPLES {
			let Ok(sample) = consumer.pop() else {
				break;
			};
			frame[filled] = sample;
			filled += 1;
		}
		let stopping = stop.load(Ordering::Acquire);
		if filled == 0 && stopping {
			break;
		}
		if filled < FRAME_SAMPLES && !stopping {
			std::thread::sleep(ENCODER_IDLE);
			continue;
		}
		if encoded.samples + filled as u64 > MAX_SAMPLES {
			stop.store(true, Ordering::Release);
			break;
		}
		let count = filled;
		let peak = frame[..count]
			.iter()
			.fold(0.0f32, |peak, sample| peak.max(sample.abs()))
			.clamp(0.0, 1.0);
		// A short final frame is padded with silence; the Ogg granule trims it back off.
		frame[count..].fill(0.0);
		let Ok(length) = encoder.encode_float(&frame, &mut packet) else {
			break;
		};
		if bytes + length > MAX_ENCODED_BYTES {
			stop.store(true, Ordering::Release);
			break;
		}
		bytes += length;
		encoded.packets.push(packet[..length].to_vec());
		encoded.samples += count as u64;
		encoded.peaks.push((peak * 255.0).round() as u8);
		filled = 0;
	}
	encoded
}

/// Reduce per-frame peaks to the 256 buckets Discord stores on a voice message.
fn waveform(peaks: &[u8]) -> Vec<u8> {
	let mut waveform = vec![0u8; WAVEFORM_BUCKETS];
	let total = peaks.len();
	if total == 0 {
		return waveform;
	}
	for (bucket, value) in waveform.iter_mut().enumerate() {
		let start = bucket * total / WAVEFORM_BUCKETS;
		let end = ((bucket + 1) * total / WAVEFORM_BUCKETS)
			.max(start + 1)
			.min(total);
		*value = peaks[start.min(total - 1)..end]
			.iter()
			.copied()
			.max()
			.unwrap_or(0);
	}
	waveform
}

fn opus_head() -> [u8; 19] {
	let mut head = [0u8; 19];
	head[..8].copy_from_slice(b"OpusHead");
	head[8] = 1;
	head[9] = 1;
	head[10..12].copy_from_slice(&PRE_SKIP.to_le_bytes());
	head[12..16].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
	head[16..18].copy_from_slice(&0i16.to_le_bytes());
	head[18] = 0;
	head
}

fn opus_tags() -> Vec<u8> {
	let vendor = b"MelonDiscord";
	let mut tags = Vec::with_capacity(8 + 4 + vendor.len() + 4);
	tags.extend_from_slice(b"OpusTags");
	tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
	tags.extend_from_slice(vendor);
	tags.extend_from_slice(&0u32.to_le_bytes());
	tags
}

/// Mux mono Opus packets into one RFC 7845 Ogg stream: the `OpusHead` and `OpusTags` pages,
/// then audio pages carrying whole packets and an EOS-marked final page.
pub fn mux_ogg_opus(packets: &[Vec<u8>], total_samples: u64) -> Vec<u8> {
	let payload = packets.iter().map(Vec::len).sum::<usize>();
	let mut out = Vec::with_capacity(payload + packets.len() * MAX_LACING + 1024);
	let mut sequence = 0;
	let head = opus_head();
	push_page(&mut out, 0x02, 0, sequence, &[19], &head);
	sequence += 1;
	let tags = opus_tags();
	push_page(&mut out, 0, 0, sequence, &[tags.len() as u8], &tags);
	sequence += 1;
	let mut index = 0;
	while index < packets.len() {
		let mut lacing = Vec::with_capacity(MAX_LACING);
		let mut body = Vec::new();
		let mut end = index;
		while end < packets.len() {
			let packet = &packets[end];
			let segments = packet.len() / MAX_LACING + 1;
			// Pages hold at most 255 lacing values and this muxer never splits a packet, so a
			// packet too large for one page ends the stream instead of corrupting it.
			if segments > MAX_LACING || (!lacing.is_empty() && lacing.len() + segments > MAX_LACING)
			{
				break;
			}
			lacing.extend(std::iter::repeat_n(u8::MAX, packet.len() / MAX_LACING));
			lacing.push((packet.len() % MAX_LACING) as u8);
			body.extend_from_slice(packet);
			end += 1;
		}
		if end == index {
			break;
		}
		let granule =
			u64::from(PRE_SKIP) + total_samples.saturating_mul(end as u64) / packets.len() as u64;
		let flags = if end == packets.len() { 0x04 } else { 0 };
		push_page(&mut out, flags, granule, sequence, &lacing, &body);
		sequence += 1;
		index = end;
	}
	out
}

fn push_page(
	out: &mut Vec<u8>,
	flags: u8,
	granule: u64,
	sequence: u32,
	lacing: &[u8],
	payload: &[u8],
) {
	let start = out.len();
	out.extend_from_slice(b"OggS");
	out.push(0);
	out.push(flags);
	out.extend_from_slice(&granule.to_le_bytes());
	out.extend_from_slice(&SERIAL.to_le_bytes());
	out.extend_from_slice(&sequence.to_le_bytes());
	out.extend_from_slice(&[0; 4]);
	out.push(lacing.len() as u8);
	out.extend_from_slice(lacing);
	out.extend_from_slice(payload);
	let crc = ogg_crc32(&out[start..]);
	out[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
}

/// The Ogg CRC-32: polynomial 0x04C11DB7, initial value 0, MSB first, no reflection and no
/// final XOR. The page CRC field is zeroed while it is computed.
fn ogg_crc32(bytes: &[u8]) -> u32 {
	let mut crc = 0u32;
	for &byte in bytes {
		crc ^= u32::from(byte) << 24;
		for _ in 0..8 {
			crc = if crc & 0x8000_0000 != 0 {
				(crc << 1) ^ 0x04c1_1db7
			} else {
				crc << 1
			};
		}
	}
	crc
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::io::Cursor;

	struct Page {
		flags: u8,
		granule: u64,
		sequence: u32,
		lacing: usize,
		payload: Vec<u8>,
		crc_matches: bool,
	}

	fn pages(bytes: &[u8]) -> Vec<Page> {
		let mut pages = Vec::new();
		let mut offset = 0;
		while offset < bytes.len() {
			let header = &bytes[offset..offset + 27];
			assert_eq!(&header[..4], b"OggS");
			assert_eq!(header[4], 0, "Ogg version");
			let count = usize::from(header[26]);
			let lacing = &bytes[offset + 27..offset + 27 + count];
			let size = lacing
				.iter()
				.map(|segment| usize::from(*segment))
				.sum::<usize>();
			let end = offset + 27 + count + size;
			let mut page = bytes[offset..end].to_vec();
			let stored = u32::from_le_bytes(header[22..26].try_into().unwrap());
			page[22..26].fill(0);
			pages.push(Page {
				flags: header[5],
				granule: u64::from_le_bytes(header[6..14].try_into().unwrap()),
				sequence: u32::from_le_bytes(header[18..22].try_into().unwrap()),
				lacing: count,
				payload: bytes[offset + 27 + count..end].to_vec(),
				crc_matches: stored == ogg_crc32(&page),
			});
			offset = end;
		}
		pages
	}

	/// Encode steady 440 Hz mono audio the way the recorder does, one packet per 20 ms frame.
	fn tone(duration: Duration) -> Vec<Vec<u8>> {
		let samples = (f64::from(SAMPLE_RATE) * duration.as_secs_f64()) as usize;
		let mut encoder = Encoder::new(SAMPLE_RATE, Channels::Mono, Application::Voip).unwrap();
		encoder.set_bitrate(Bitrate::Bits(32_000)).unwrap();
		encoder.set_vbr(true).unwrap();
		encoder.set_signal(Signal::Voice).unwrap();
		let mut packet = [0u8; PACKET_BYTES];
		let mut packets = Vec::new();
		for frame in 0..samples / FRAME_SAMPLES {
			let input: [f32; FRAME_SAMPLES] = std::array::from_fn(|sample| {
				let index = (frame * FRAME_SAMPLES + sample) as f64;
				(std::f64::consts::TAU * 440.0 * index / f64::from(SAMPLE_RATE)).sin() as f32 * 0.5
			});
			let length = encoder.encode_float(&input, &mut packet).unwrap();
			packets.push(packet[..length].to_vec());
		}
		packets
	}

	/// Decode with the app's own Ogg/Opus path, which applies the OpusHead pre-skip and the
	/// final page's end trim. `audio::decode` itself is private to `audio`, but
	/// `decode_stream` is crate-visible and is the same decoder attachment playback uses.
	fn decode_ogg(bytes: &[u8]) -> (Vec<f32>, u32) {
		let mut samples = Vec::new();
		let mut rate = 0;
		crate::audio::decode_stream(
			Box::new(Cursor::new(bytes.to_vec())),
			&|| true,
			&mut |data, _channels, sample_rate, _| {
				rate = sample_rate;
				samples.extend_from_slice(data);
				Ok(())
			},
		)
		.expect("the muxed stream decodes with the app's audio path");
		(samples, rate)
	}

	#[test]
	fn ogg_crc32_matches_the_reference_algorithm() {
		assert_eq!(ogg_crc32(b"123456789"), 0x89a1_897f);
	}

	#[test]
	fn opus_head_and_tags_follow_rfc_7845() {
		let ogg = mux_ogg_opus(&[], 0);
		let pages = pages(&ogg);
		assert_eq!(pages.len(), 2);
		let head = &pages[0];
		assert_eq!(head.flags, 0x02, "BOS");
		assert_eq!(head.granule, 0);
		assert_eq!(head.sequence, 0);
		assert!(head.crc_matches);
		assert_eq!(head.payload.len(), 19);
		assert_eq!(&head.payload[..8], b"OpusHead");
		assert_eq!(head.payload[8], 1, "version");
		assert_eq!(head.payload[9], 1, "channels");
		assert_eq!(
			u16::from_le_bytes([head.payload[10], head.payload[11]]),
			PRE_SKIP
		);
		assert_eq!(
			u32::from_le_bytes(head.payload[12..16].try_into().unwrap()),
			SAMPLE_RATE
		);
		assert_eq!(
			i16::from_le_bytes(head.payload[16..18].try_into().unwrap()),
			0
		);
		assert_eq!(head.payload[18], 0, "mapping family");
		let tags = &pages[1];
		assert_eq!(tags.flags & 0x06, 0);
		assert_eq!(tags.granule, 0);
		assert_eq!(tags.sequence, 1);
		assert!(tags.crc_matches);
		assert_eq!(&tags.payload[..8], b"OpusTags");
		let vendor = u32::from_le_bytes(tags.payload[8..12].try_into().unwrap()) as usize;
		assert_eq!(&tags.payload[12..12 + vendor], b"MelonDiscord");
		assert_eq!(
			u32::from_le_bytes(tags.payload[12 + vendor..16 + vendor].try_into().unwrap()),
			0,
			"comment count"
		);
	}

	#[test]
	fn pages_group_under_the_lacing_limit_and_the_last_page_is_eos() {
		let packets = vec![vec![0u8; 300]; 200];
		let total = 200 * FRAME_SAMPLES as u64;
		let ogg = mux_ogg_opus(&packets, total);
		let pages = pages(&ogg);
		assert_eq!(pages.len(), 4, "two header pages and two audio pages");
		assert_eq!(pages[2].lacing, 254, "127 two-segment packets");
		assert_eq!(pages[3].lacing, 146);
		assert_eq!(pages[2].granule, u64::from(PRE_SKIP) + total * 127 / 200);
		assert_eq!(pages[3].granule, u64::from(PRE_SKIP) + total);
		for (index, page) in pages.iter().enumerate() {
			assert_eq!(page.sequence as usize, index);
			assert!(page.crc_matches, "page {index} CRC");
			assert_eq!(page.flags & 0x04 != 0, index == pages.len() - 1, "EOS");
			assert!(page.lacing <= MAX_LACING);
		}
	}

	#[test]
	fn one_second_tone_round_trips_through_ogg_opus() {
		let packets = tone(Duration::from_secs(1));
		assert_eq!(packets.len(), 50);
		let ogg = mux_ogg_opus(&packets, u64::from(SAMPLE_RATE));
		let pages = pages(&ogg);
		assert_eq!(pages.len(), 3, "the whole second fits one audio page");
		assert_eq!(pages[2].granule, u64::from(PRE_SKIP) + SAMPLE_RATE as u64);
		assert!(pages[2].flags & 0x04 != 0);
		let (samples, rate) = decode_ogg(&ogg);
		assert_eq!(rate, SAMPLE_RATE);
		// The decoder drops the pre-skip; the take ends within one frame of a full second.
		assert!(
			(47_000..=48_000).contains(&samples.len()),
			"{} samples",
			samples.len()
		);
		let middle = &samples[6_000..40_000];
		let crossings = middle
			.windows(2)
			.filter(|pair| (pair[0] < 0.0) != (pair[1] < 0.0))
			.count();
		let seconds = middle.len() as f64 / f64::from(SAMPLE_RATE);
		let hz = crossings as f64 / (2.0 * seconds);
		assert!((hz - 440.0).abs() < 5.0, "{hz} Hz");
		let rms =
			(middle.iter().map(|sample| sample * sample).sum::<f32>() / middle.len() as f32).sqrt();
		assert!(rms > 0.1, "{rms}");
	}

	#[test]
	fn waveform_is_256_peak_buckets() {
		assert_eq!(waveform(&[]), vec![0; WAVEFORM_BUCKETS]);
		assert_eq!(waveform(&[0; 50]), vec![0; WAVEFORM_BUCKETS]);
		let short = waveform(&[0, 0, 255, 255]);
		assert_eq!(short.len(), WAVEFORM_BUCKETS);
		assert_eq!(short.iter().copied().max(), Some(255));
		// Ten minutes of alternating silence and full scale still fills exactly 256 buckets.
		let peaks: Vec<u8> = (0..30_000)
			.map(|index| if index % 2 == 0 { 0 } else { 255 })
			.collect();
		let buckets = waveform(&peaks);
		assert_eq!(buckets.len(), WAVEFORM_BUCKETS);
		assert!(buckets.iter().all(|peak| *peak == 255));
	}
}
