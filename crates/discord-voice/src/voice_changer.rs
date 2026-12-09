//! Microphone voice changer and the time-stretch core shared with voice-message playback.
//!
//! The shifter is a two-head granular delay line: each head reads the input at the pitch
//! ratio while the transport advances at the time-scale ratio, and a grain reset every
//! [`GRAIN`] samples keeps duration bounded. Both heads carry a complementary raised-cosine
//! window, so their sum is one and a head only jumps while its own window is silent.
//! Every buffer is allocated once; [`Stretch::push`] and [`Stretch::pull`] never allocate,
//! lock or block, and an off voice changer leaves the microphone frame untouched.

use model::voice_settings::{VoiceChanger as VoiceChangerSettings, VoiceChangerPreset};
use std::f32::consts::TAU;

/// Grain length. At 48 kHz this is about 21 ms, short enough for speech and long enough to
/// keep the crossfade from sounding like a buzz.
const GRAIN: usize = 1024;
/// The second head sits half a grain behind the first.
const HALF: f64 = GRAIN as f64 * 0.5;
/// Power-of-two ring; holds the 1.5 grains the two heads can look ahead.
const CAPACITY: usize = 4096;

/// Allocation-free two-head granular time stretcher and pitch shifter.
pub struct Stretch<const CH: usize> {
	ring: Box<[[f32; CH]]>,
	window: Box<[f32]>,
	mask: usize,
	write: usize,
	written: u64,
	/// Input position the grains read from; advances at the time-scale rate.
	transport: f64,
	phase_a: f64,
	phase_b: f64,
}

impl<const CH: usize> Stretch<CH> {
	pub fn new() -> Self {
		Self {
			ring: vec![[0.0; CH]; CAPACITY].into_boxed_slice(),
			window: (0..=GRAIN)
				.map(|index| {
					let angle = TAU * index as f32 / GRAIN as f32;
					0.5 - 0.5 * angle.cos()
				})
				.collect(),
			mask: CAPACITY - 1,
			write: 0,
			written: 0,
			transport: 0.0,
			phase_a: 0.0,
			phase_b: HALF,
		}
	}

	/// Drops all buffered audio; the next pull starts from silence.
	pub fn reset(&mut self) {
		self.write = 0;
		self.written = 0;
		self.transport = 0.0;
		self.phase_a = 0.0;
		self.phase_b = HALF;
	}

	/// Input samples pushed so far, used to prime the playback shifter.
	pub fn buffered(&self) -> u64 {
		self.written
	}

	/// Input position the transport has reached; once it passes [`Self::buffered`] the real
	/// tail has been read and only flush silence remains.
	pub fn consumed(&self) -> f64 {
		self.transport
	}

	/// Samples the shifter can look ahead of its first grain; prime this much before pulling.
	pub const fn priming(&self) -> u64 {
		GRAIN as u64 + 2
	}

	pub fn push(&mut self, frame: [f32; CH]) {
		self.ring[self.write] = frame;
		self.write = (self.write + 1) & self.mask;
		self.written += 1;
	}

	/// Produces one output sample, consuming `speed` input samples on average while reading
	/// each grain at `pitch`. Returns `None` until the heads have enough written input.
	pub fn pull(&mut self, speed: f32, pitch: f32) -> Option<[f32; CH]> {
		let a = self.transport + self.phase_a;
		let b = self.transport + self.phase_b;
		let written = self.written as f64;
		if a + 1.0 > written || b + 1.0 > written {
			return None;
		}
		let weight = self.window_at(self.phase_a);
		let first = self.read(a);
		let second = self.read(b);
		let mut output = [0.0; CH];
		for (channel, value) in output.iter_mut().enumerate() {
			*value = first[channel] * weight + second[channel] * (1.0 - weight);
		}
		let speed = f64::from(speed.clamp(0.25, 4.0));
		let pitch = f64::from(pitch.clamp(0.25, 4.0));
		self.transport += speed;
		// Each grain reads at the pitch rate while its start moves at the transport rate.
		// A grain reset is therefore a jump of one grain backwards (pitch up) or forwards
		// (pitch down or time compression), always while its own window is silent.
		let drift = pitch - speed;
		self.phase_a += drift;
		while self.phase_a >= GRAIN as f64 {
			self.phase_a -= GRAIN as f64;
		}
		while self.phase_a < 0.0 {
			self.phase_a += GRAIN as f64;
		}
		self.phase_b += drift;
		while self.phase_b >= GRAIN as f64 {
			self.phase_b -= GRAIN as f64;
		}
		while self.phase_b < 0.0 {
			self.phase_b += GRAIN as f64;
		}
		Some(output)
	}

	fn window_at(&self, phase: f64) -> f32 {
		let index = phase.floor() as usize;
		let fraction = (phase - index as f64) as f32;
		let low = self.window[index.min(GRAIN)];
		let high = self.window[(index + 1).min(GRAIN)];
		low + (high - low) * fraction
	}

	fn read(&self, position: f64) -> [f32; CH] {
		let base = position.floor();
		let fraction = (position - base) as f32;
		let mask = self.mask as i64;
		let first = (base as i64 & mask) as usize;
		let second = (first + 1) & self.mask;
		let mut output = [0.0; CH];
		for (channel, value) in output.iter_mut().enumerate() {
			*value = self.ring[first][channel]
				+ (self.ring[second][channel] - self.ring[first][channel]) * fraction;
		}
		output
	}
}

impl<const CH: usize> Default for Stretch<CH> {
	fn default() -> Self {
		Self::new()
	}
}

struct LowPass {
	alpha: f32,
	value: f32,
}

impl LowPass {
	fn new() -> Self {
		Self {
			alpha: 0.0,
			value: 0.0,
		}
	}
	fn reset(&mut self, rate: f32, cutoff: f32) {
		self.alpha = 1.0 - (-TAU * cutoff / rate).exp();
		self.value = 0.0;
	}
	fn process(&mut self, sample: f32) -> f32 {
		self.value += self.alpha * (sample - self.value);
		self.value
	}
}

/// Second-order band-pass with the constant-peak form, for the radio preset.
struct BandPass {
	b0: f32,
	b1: f32,
	b2: f32,
	a1: f32,
	a2: f32,
	x1: f32,
	x2: f32,
	y1: f32,
	y2: f32,
}

impl BandPass {
	fn new() -> Self {
		Self {
			b0: 0.0,
			b1: 0.0,
			b2: 0.0,
			a1: 0.0,
			a2: 0.0,
			x1: 0.0,
			x2: 0.0,
			y1: 0.0,
			y2: 0.0,
		}
	}
	fn reset(&mut self, rate: f32, center: f32, q: f32) {
		let omega = TAU * center / rate;
		let (sin, cos) = omega.sin_cos();
		let alpha = sin / (2.0 * q);
		let a0 = 1.0 + alpha;
		self.b0 = alpha / a0;
		self.b1 = 0.0;
		self.b2 = -alpha / a0;
		self.a1 = -2.0 * cos / a0;
		self.a2 = (1.0 - alpha) / a0;
		self.x1 = 0.0;
		self.x2 = 0.0;
		self.y1 = 0.0;
		self.y2 = 0.0;
	}
	fn process(&mut self, sample: f32) -> f32 {
		let output = self.b0 * sample + self.b1 * self.x1 + self.b2 * self.x2
			- self.a1 * self.y1
			- self.a2 * self.y2;
		self.x2 = self.x1;
		self.x1 = sample;
		self.y2 = self.y1;
		self.y1 = output;
		output
	}
}

/// The microphone effect. Presets switch on the worker thread, never in a device callback.
pub struct VoiceChanger {
	stretch: Stretch<1>,
	low_pass: LowPass,
	band_pass: BandPass,
	carrier: f32,
	carrier_step: f32,
	preset: VoiceChangerPreset,
	pitch: i8,
	ratio: f32,
	active: bool,
	rate: f32,
}

impl VoiceChanger {
	/// 48 kHz is the one capture rate every microphone stream is resampled to.
	pub fn new(rate: f32) -> Self {
		let carrier_hz = 65.0;
		let mut changer = Self {
			stretch: Stretch::new(),
			low_pass: LowPass::new(),
			band_pass: BandPass::new(),
			carrier: 0.0,
			carrier_step: TAU * carrier_hz / rate,
			preset: VoiceChangerPreset::Off,
			pitch: 0,
			ratio: 1.0,
			active: false,
			rate,
		};
		changer.low_pass.reset(rate, 1_800.0);
		changer.band_pass.reset(rate, 1_850.0, 0.6);
		changer
	}

	pub fn reset(&mut self) {
		self.stretch.reset();
		self.carrier = 0.0;
		self.active = false;
	}

	/// Applies the selected effect in place. An off preset returns without touching the frame.
	pub fn process(&mut self, frame: &mut [f32], settings: VoiceChangerSettings) {
		let settings = settings.sanitized();
		if settings.preset == VoiceChangerPreset::Off {
			if self.active {
				self.reset();
			}
			return;
		}
		if !self.active || settings.preset != self.preset || settings.pitch_semitones != self.pitch
		{
			self.stretch.reset();
			self.carrier = 0.0;
			self.preset = settings.preset;
			self.pitch = settings.pitch_semitones;
			self.ratio = 2.0f32.powf(self.semitones() as f32 / 12.0);
			self.active = true;
			self.low_pass.reset(self.rate, 1_800.0);
			self.band_pass.reset(self.rate, 1_850.0, 0.6);
		}
		match settings.preset {
			VoiceChangerPreset::Off => {}
			VoiceChangerPreset::Deeper
			| VoiceChangerPreset::Higher
			| VoiceChangerPreset::Chipmunk
			| VoiceChangerPreset::Custom => {
				for sample in frame.iter_mut() {
					self.stretch.push([*sample]);
					let shifted = self
						.stretch
						.pull(1.0, self.ratio)
						.map_or(0.0, |value| value[0]);
					*sample = clean(shifted);
				}
			}
			VoiceChangerPreset::Demon => {
				for sample in frame.iter_mut() {
					self.stretch.push([*sample]);
					let shifted = self
						.stretch
						.pull(1.0, self.ratio)
						.map_or(0.0, |value| value[0]);
					*sample = clean(self.low_pass.process(shifted));
				}
			}
			VoiceChangerPreset::Robot => {
				for sample in frame.iter_mut() {
					self.carrier += self.carrier_step;
					if self.carrier >= TAU {
						self.carrier -= TAU;
					}
					let modulation = self.carrier.sin();
					*sample = clean(*sample * (0.35 + 0.65 * modulation) * 1.4);
				}
			}
			VoiceChangerPreset::Radio => {
				for sample in frame.iter_mut() {
					let filtered = self.band_pass.process(*sample);
					*sample = clean((filtered * 1.6).tanh() * 0.8);
				}
			}
		}
	}

	fn semitones(&self) -> i8 {
		match self.preset {
			VoiceChangerPreset::Deeper => -4,
			VoiceChangerPreset::Higher => 4,
			VoiceChangerPreset::Chipmunk => 8,
			VoiceChangerPreset::Demon => -8,
			VoiceChangerPreset::Custom => self.pitch,
			VoiceChangerPreset::Off | VoiceChangerPreset::Robot | VoiceChangerPreset::Radio => 0,
		}
	}
}

fn clean(sample: f32) -> f32 {
	if sample.is_finite() {
		sample.clamp(-1.0, 1.0)
	} else {
		0.0
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sine(frequency: f32, rate: f32, samples: usize) -> Vec<f32> {
		(0..samples)
			.map(|index| (TAU * frequency * index as f32 / rate).sin() * 0.5)
			.collect()
	}

	fn zero_crossings(samples: &[f32]) -> usize {
		samples
			.windows(2)
			.filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
			.count()
	}

	/// Dominant frequency of a sine, from upward zero crossings over `samples.len()`.
	fn crossing_frequency(samples: &[f32], rate: f32) -> f32 {
		zero_crossings(samples) as f32 * rate / samples.len() as f32
	}

	#[test]
	fn off_is_a_bit_exact_pass_through() {
		let mut changer = VoiceChanger::new(48_000.0);
		let mut frame: [f32; 960] =
			std::array::from_fn(|index| ((index as f32) * 0.0123).sin() * 0.9);
		let before = frame;
		changer.process(&mut frame, VoiceChangerSettings::default());
		assert_eq!(frame, before);
		assert!(!changer.active);
	}

	#[test]
	fn an_octave_up_doubles_the_frequency_and_keeps_the_sample_count() {
		let rate = 48_000.0;
		let input = sine(750.0, rate, 960 * 20);
		let mut changer = VoiceChanger::new(rate);
		let settings = VoiceChangerSettings {
			preset: VoiceChangerPreset::Custom,
			pitch_semitones: 12,
		};
		let mut output = Vec::with_capacity(input.len());
		for block in input.as_chunks::<960>().0 {
			let mut frame = *block;
			changer.process(&mut frame, settings);
			output.extend_from_slice(&frame);
		}
		assert_eq!(output.len(), input.len(), "pitch shifting keeps duration");
		let before = crossing_frequency(&input[960 * 4..], rate);
		let after = crossing_frequency(&output[960 * 4..], rate);
		assert!(
			(after / before - 2.0).abs() < 0.1,
			"expected an octave up, {before} Hz became {after} Hz"
		);
		assert!(output.iter().all(|sample| sample.is_finite()));
	}

	#[test]
	fn time_stretch_plays_faster_at_the_same_pitch() {
		let rate = 48_000;
		let input = sine(750.0, rate as f32, 48_000);
		let mut stretch = Stretch::<1>::new();
		for sample in &input {
			stretch.push([*sample]);
		}
		let mut output = Vec::new();
		let mut silence = 0;
		while let Some(frame) = stretch.pull(2.0, 1.0) {
			output.push(frame[0]);
			silence += 1;
			if silence > input.len() {
				panic!("the shifter never ran out of input");
			}
		}
		let played = output.len();
		assert!(
			played as f32 / input.len() as f32 > 0.45
				&& played as f32 / (input.len() as f32) < 0.52,
			"2x playback should use about half the samples, used {played}"
		);
		let before = crossing_frequency(&input[4_000..], rate as f32);
		let after = crossing_frequency(&output[4_000..], rate as f32);
		assert!(
			(after / before - 1.0).abs() < 0.05,
			"time stretching must keep pitch, {before} Hz became {after} Hz"
		);
	}

	#[test]
	fn loud_input_stays_finite_and_bounded() {
		let rate = 48_000.0;
		let mut changer = VoiceChanger::new(rate);
		for preset in [
			VoiceChangerPreset::Deeper,
			VoiceChangerPreset::Higher,
			VoiceChangerPreset::Chipmunk,
			VoiceChangerPreset::Demon,
			VoiceChangerPreset::Robot,
			VoiceChangerPreset::Radio,
		] {
			let settings = VoiceChangerSettings {
				preset,
				pitch_semitones: 12,
			};
			for block in 0..8 {
				let mut frame: [f32; 960] =
					std::array::from_fn(|index| if (index + block) % 2 == 0 { 4.0 } else { -4.0 });
				changer.process(&mut frame, settings);
				assert!(
					frame
						.iter()
						.all(|sample| sample.is_finite() && sample.abs() <= 1.0),
					"{preset:?} left an invalid sample"
				);
			}
		}
	}

	#[test]
	#[ignore = "manual CPU measurement"]
	fn measure_frame_cost() {
		let mut changer = VoiceChanger::new(48_000.0);
		let settings = VoiceChangerSettings {
			preset: VoiceChangerPreset::Chipmunk,
			pitch_semitones: 0,
		};
		let mut frame = [0.1f32; 960];
		for _ in 0..100 {
			changer.process(&mut frame, settings);
		}
		let start = std::time::Instant::now();
		for _ in 0..10_000 {
			changer.process(&mut frame, settings);
			frame[0] = 0.1;
		}
		let elapsed = start.elapsed();
		println!(
			"voice changer: {:.3} us per 20 ms frame",
			elapsed.as_secs_f64() * 1e6 / 10_000.0
		);
	}
}
