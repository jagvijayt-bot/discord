//! Built-in PerformanceOverlay: frame rate, UI build time and memory in a corner of the
//! window. Build time is this crate's own work per frame; GPU and driver time are not in it.
use crate::design;
use client_core::State;
use egui::RichText;
use std::{
	collections::VecDeque,
	time::{Duration, Instant},
};

/// Frames older than this leave the averages.
const WINDOW: Duration = Duration::from_secs(2);
/// Bounds the sample queue whatever the frame rate.
const MAX_SAMPLES: usize = 1024;
/// How often the desktop app is asked for a fresh memory figure.
const FOOTPRINT_EVERY: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(crate) struct Overlay {
	frames: VecDeque<(Instant, Duration)>,
	footprint: Option<u64>,
	footprint_at: Option<Instant>,
}

/// Frames in the last second, and average and worst build time over the window, in ms.
fn stats(frames: &VecDeque<(Instant, Duration)>, now: Instant) -> (usize, f32, f32) {
	let fps = frames
		.iter()
		.filter(|(at, _)| now.duration_since(*at) <= Duration::from_secs(1))
		.count();
	let millis: Vec<f32> = frames
		.iter()
		.map(|(_, took)| took.as_secs_f32() * 1000.0)
		.collect();
	let average = if millis.is_empty() {
		0.0
	} else {
		millis.iter().sum::<f32>() / millis.len() as f32
	};
	let worst = millis.iter().copied().fold(0.0, f32::max);
	(fps, average, worst)
}

impl Overlay {
	pub(crate) fn record(&mut self, took: Duration) {
		let now = Instant::now();
		self.frames.push_back((now, took));
		while self.frames.len() > MAX_SAMPLES
			|| self
				.frames
				.front()
				.is_some_and(|(at, _)| now.duration_since(*at) > WINDOW)
		{
			self.frames.pop_front();
		}
	}

	pub(crate) fn footprint_due(&self) -> bool {
		self.footprint_at
			.is_none_or(|at| at.elapsed() >= FOOTPRINT_EVERY)
	}

	pub(crate) fn set_footprint(&mut self, bytes: Option<u64>) {
		self.footprint = bytes;
		self.footprint_at = Some(Instant::now());
	}

	pub(crate) fn show(
		&self,
		ctx: &egui::Context,
		state: &State,
		textures: (usize, usize),
		animations: (usize, usize),
	) {
		let colors = design::palette_for(ctx);
		let (fps, average, worst) = stats(&self.frames, Instant::now());
		let memory = self.footprint.map_or_else(
			|| "unavailable".to_owned(),
			|bytes| format!("{:.0} MB", bytes as f64 / (1024.0 * 1024.0)),
		);
		let mib = |bytes: usize| bytes as f64 / (1024.0 * 1024.0);
		let messages = state.resident_history_bytes();
		let cache_total = textures.0 + animations.0 + messages;
		let rows = [
			("FPS", fps.to_string()),
			(
				"UI BUILD",
				format!("{average:.1} ms avg · {worst:.1} ms worst"),
			),
			("MEMORY", memory),
			("CACHE", format!("{:.0} MB in caches", mib(cache_total))),
			(
				"TEXTURES",
				format!("{:.0} / {:.0} MB", mib(textures.0), mib(textures.1)),
			),
			(
				"ANIMATIONS",
				format!("{:.0} / {:.0} MB", mib(animations.0), mib(animations.1)),
			),
			(
				"MESSAGES",
				format!(
					"{} rows · {:.0} MB",
					state.resident_history_rows(),
					mib(messages)
				),
			),
		];
		egui::Area::new(egui::Id::unique("performance-overlay"))
			.order(egui::Order::Foreground)
			.anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -84.0))
			.interactable(false)
			.show(ctx, |ui| {
				// It floats, so the dashboard's panel fill, hairline and soft offset shadow.
				egui::Frame::new()
					.fill(colors.raised)
					.corner_radius(14)
					.stroke(egui::Stroke::new(1.0, colors.border))
					.shadow(egui::Shadow {
						offset: [0, 16],
						blur: 40,
						spread: 0,
						color: egui::Color32::from_black_alpha(128),
					})
					.inner_margin(egui::Margin::symmetric(14, 10))
					.show(ui, |ui| {
						egui::Grid::new("performance-overlay-rows")
							.num_columns(2)
							.spacing(egui::vec2(16.0, 6.0))
							.show(ui, |ui| {
								for (label, value) in rows {
									ui.label(
										RichText::new(label)
											.monospace()
											.size(11.0)
											.extra_letter_spacing(0.9)
											.color(colors.muted),
									);
									ui.label(
										RichText::new(value)
											.monospace()
											.size(12.0)
											.color(colors.text_strong),
									);
									ui.end_row();
								}
							});
					});
			});
		// Keep the numbers moving while the overlay is on, without a busy loop.
		ctx.request_repaint_after(Duration::from_millis(500));
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn stats_count_the_last_second_and_average_the_window() {
		let now = Instant::now();
		let frames: VecDeque<_> = [
			(now - Duration::from_millis(1500), Duration::from_millis(10)),
			(now - Duration::from_millis(500), Duration::from_millis(2)),
			(now, Duration::from_millis(6)),
		]
		.into();
		let (fps, average, worst) = stats(&frames, now);
		assert_eq!(fps, 2);
		assert!((average - 6.0).abs() < 0.01);
		assert!((worst - 10.0).abs() < 0.01);
		assert_eq!(stats(&VecDeque::new(), now), (0, 0.0, 0.0));
	}

	#[test]
	fn old_and_excess_samples_leave_the_queue() {
		let mut overlay = Overlay::default();
		for _ in 0..MAX_SAMPLES + 10 {
			overlay.record(Duration::from_micros(1));
		}
		assert_eq!(overlay.frames.len(), MAX_SAMPLES);
	}
}
