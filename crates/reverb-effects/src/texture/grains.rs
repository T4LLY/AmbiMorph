//! Continuous, causal granular delay with staggered Hann windows.
use super::{count, finite, info, overlap_gain, range, samples};
use crate::time::Ring;
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{PrepareError, PreparedInfo, PreparedModule};

struct Voice {
    age: usize,
    jitter: f32,
    ratio: f32,
}
struct Grains {
    ring: Ring,
    window: Vec<f32>,
    voices: Vec<Voice>,
    seed: u32,
    initial_seed: u32,
    jitter: f32,
    base: f32,
    reverse: bool,
    gain: f32,
    info: PreparedInfo,
}
pub(super) fn prepare(
    spec: PrepareSpec,
    grain_ms: f32,
    jitter_ms: f32,
    cents: f32,
    voices: usize,
    reverse: bool,
    channel: u32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let rate = spec.sample_rate();
    let n = samples(range(grain_ms, 20.0, 300.0)?, rate);
    let jitter = range(jitter_ms, 0.0, 500.0)? * rate / 1000.0;
    let cents = range(cents, 0.0, 1200.0)?;
    let voices = count(voices, 2, 16)?;
    let window = (0..n)
        .map(|i| (std::f32::consts::PI * i as f32 / n as f32).sin().powi(2))
        .collect::<Vec<_>>();
    let base = n as f32 + 2.0;
    let len = (base + jitter + n as f32 * 3.0).ceil() as usize + 3;
    let spread = jitter
        + n as f32 * (2.0_f32.powf(cents / 1200.0) - 1.0)
        + if reverse { n as f32 } else { 0.0 };
    // Staggered Hann windows have approximately 2N/3 effective voices.
    let gain = overlap_gain(2.0 * voices as f32 / 3.0, spread * 1000.0 / rate);
    let voices = (0..voices)
        .map(|i| Voice {
            age: i * n / voices,
            jitter: 0.0,
            ratio: 2.0_f32.powf(cents * (2.0 * i as f32 / (voices - 1) as f32 - 1.0) / 1200.0),
        })
        .collect::<Vec<_>>();
    let bytes =
        (len + n) * 4 + std::mem::size_of_val(voices.as_slice()) + std::mem::size_of::<Grains>();
    let mut g = Grains {
        ring: Ring::new(len),
        window,
        voices,
        seed: 42,
        initial_seed: 42 ^ channel.wrapping_mul(0x9e37_79b9),
        jitter,
        base,
        reverse,
        gain,
        info: info(bytes, 1),
    };
    g.reset();
    Ok(Box::new(g))
}
fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 16777216.0
}
// Four-point Catmull-Rom interpolation avoids the high-frequency droop
// of linear interpolation on repeated fractional reads. Grain preparation
// reserves two guard samples on either side of every valid read position.
// Limit cubic overshoot to the local four-sample envelope so the prepared
// overlap gain cannot amplify a bounded input beyond its amplitude cap.
// This is feed-forward only: no contractive feedback bound is claimed.
fn cubic_read(ring: &Ring, delay: f32) -> f32 {
    let i = delay.floor() as usize;
    let t = delay - i as f32;
    let [a, b, c, d] = [
        ring.ago(i - 1),
        ring.ago(i),
        ring.ago(i + 1),
        ring.ago(i + 2),
    ];
    let p = 0.5 * (c - a);
    let q = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let r = 0.5 * (d - a) + 1.5 * (b - c);
    let y = ((r * t + q) * t + p) * t + b;
    y.clamp(a.min(b).min(c).min(d), a.max(b).max(c).max(d))
}

impl PreparedModule for Grains {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        self.ring.reset();
        self.seed = self.initial_seed;
        let voices = self.voices.len();
        for (i, v) in self.voices.iter_mut().enumerate() {
            v.age = i * self.window.len() / voices;
            v.jitter = random(&mut self.seed) * self.jitter;
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        let mut y = 0.0;
        let mut norm = 0.0;
        for v in &mut self.voices {
            let slope = if self.reverse {
                1.0 + v.ratio
            } else {
                1.0 - v.ratio
            };
            let d = self.base + v.jitter + slope * v.age as f32;
            let w = self.window[v.age];
            y += cubic_read(&self.ring, d) * w;
            norm += w;
            v.age += 1;
            if v.age == self.window.len() {
                v.age = 0;
                v.jitter = random(&mut self.seed) * self.jitter;
            }
        }
        self.ring.push(finite(x));
        finite(y / norm.max(1e-6) * self.gain)
    }
}
