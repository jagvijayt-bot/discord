//! PartyMode: a short, paint-only confetti burst from the composer when a message is sent.
//! It follows Reduce Motion like every other effect: no animation time means no burst.
use egui::{Color32, Context, Id, LayerId, Order, Pos2, Vec2};

const KEY: &str = "party-bursts";
const DURATION: f64 = 1.45;
const PARTICLES: usize = 72;

#[derive(Clone)]
struct Burst {
	start: f64,
	particles: Vec<Particle>,
}

#[derive(Clone)]
struct Particle {
	origin: Pos2,
	velocity: Vec2,
	color: Color32,
	size: f32,
	spin: f32,
	turn: f32,
}

/// A deterministic 0..1 sequence: particles vary without a random-number dependency.
fn noise(seed: u32) -> f32 {
	let value = (f32::from(seed as u16) * 12.9898).sin() * 43_758.547;
	(value - value.floor()).clamp(0.0, 1.0)
}

pub(crate) fn burst(ctx: &Context) {
	if ctx.global_style().animation_time <= 0.0 {
		return;
	}
	let rect = ctx.content_rect();
	let origin = Pos2::new(rect.center().x, rect.bottom() - 96.0);
	let now = ctx.input(|input| input.time);
	let colors = [
		Color32::from_rgb(0x58, 0x65, 0xF2),
		Color32::from_rgb(0x57, 0xF2, 0x87),
		Color32::from_rgb(0xFE, 0xE7, 0x5C),
		Color32::from_rgb(0xEB, 0x45, 0x9E),
		Color32::from_rgb(0x00, 0xD4, 0xFF),
		Color32::from_rgb(0xF2, 0xF3, 0xF5),
	];
	let mut particles = Vec::with_capacity(PARTICLES);
	for index in 0..PARTICLES {
		let seed = index as u32;
		let spread = (noise(seed) - 0.5) * std::f32::consts::PI * 0.95;
		let angle = -std::f32::consts::FRAC_PI_2 + spread;
		let speed = 220.0 + noise(seed.wrapping_add(41)) * 520.0;
		particles.push(Particle {
			origin: origin + Vec2::new((noise(seed.wrapping_add(17)) - 0.5) * 180.0, 0.0),
			velocity: Vec2::new(angle.cos() * speed, angle.sin() * speed),
			color: colors[index % colors.len()],
			size: 4.0 + noise(seed.wrapping_add(73)) * 5.0,
			spin: noise(seed.wrapping_add(101)) * std::f32::consts::TAU,
			turn: (noise(seed.wrapping_add(131)) - 0.5) * 14.0,
		});
	}
	ctx.data_mut(|data| {
		let bursts = data.get_temp_mut_or(Id::unique(KEY), Vec::<Burst>::new());
		bursts.push(Burst {
			start: now,
			particles,
		});
		// Sending faster than the animation cannot pile up unbounded work.
		while bursts.len() > 4 {
			bursts.remove(0);
		}
	});
	ctx.request_repaint();
}

pub(crate) fn show(ctx: &Context) {
	let now = ctx.input(|input| input.time);
	let animation = ctx.global_style().animation_time > 0.0;
	let mut bursts = ctx
		.data(|data| data.get_temp::<Vec<Burst>>(Id::unique(KEY)))
		.unwrap_or_default();
	bursts.retain(|burst| now - burst.start < DURATION);
	if bursts.is_empty() {
		return;
	}
	if animation {
		let painter = ctx.layer_painter(LayerId::new(
			Order::Foreground,
			Id::unique("party-confetti"),
		));
		for burst in &bursts {
			let t = ((now - burst.start) / DURATION) as f32;
			let alpha = (1.0 - t).max(0.0);
			for particle in &burst.particles {
				let seconds = (now - burst.start) as f32;
				let position = particle.origin
					+ particle.velocity * seconds
					+ Vec2::new(0.0, 0.5 * 1_150.0 * seconds * seconds);
				if !ctx.content_rect().contains(position) {
					continue;
				}
				let angle = particle.spin + particle.turn * seconds;
				let half = particle.size * 0.5 * (1.0 - 0.35 * t);
				let (sin, cos) = angle.sin_cos();
				let axis_x = Vec2::new(cos, sin) * half;
				let axis_y = Vec2::new(-sin, cos) * half * 0.55;
				let points = [
					position - axis_x - axis_y,
					position + axis_x - axis_y,
					position + axis_x + axis_y,
					position - axis_x + axis_y,
				];
				painter.add(egui::Shape::convex_polygon(
					points.to_vec(),
					particle.color.gamma_multiply(alpha),
					egui::Stroke::NONE,
				));
			}
		}
	}
	ctx.request_repaint_after(std::time::Duration::from_millis(16));
	ctx.data_mut(|data| data.insert_temp(Id::unique(KEY), bursts));
}
