//! Bounded local stretching by overlapping delayed, pitch-preserving grains.
//! A live stream cannot sustain a global non-unity duration ratio indefinitely.
use super::{count, finite, info, overlap_gain, range, samples};
use crate::time::Ring;
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{PrepareError, PreparedInfo, PreparedModule};

struct Stretch {
    ring: Ring,
    window: Vec<f32>,
    ages: Vec<usize>,
    offsets: Vec<usize>,
    gain: f32,
    info: PreparedInfo,
}

pub(super) fn prepare(
    spec: PrepareSpec,
    grain_ms: f32,
    factor: f32,
    voices: usize,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let n = samples(range(grain_ms, 20.0, 300.0)?, spec.sample_rate());
    let factor = range(factor, 1.0, 4.0)?;
    let voices = count(voices, 2, 16)?;
    let span = ((factor - 1.0) * n as f32).round() as usize;
    let len = span + 2;
    let window = (0..n)
        .map(|i| (std::f32::consts::PI * i as f32 / n as f32).sin().powi(2))
        .collect::<Vec<_>>();
    let offsets = (0..voices)
        .map(|i| 1 + i * span / (voices - 1))
        .collect::<Vec<_>>();
    let ages = (0..voices).map(|i| i * n / voices).collect::<Vec<_>>();
    let bytes = (len + window.capacity()) * std::mem::size_of::<f32>()
        + (offsets.capacity() + ages.capacity()) * std::mem::size_of::<usize>()
        + std::mem::size_of::<Stretch>();
    Ok(Box::new(Stretch {
        ring: Ring::new(len),
        window,
        ages,
        offsets,
        gain: overlap_gain(
            2.0 * voices as f32 / 3.0,
            span as f32 * 1000.0 / spec.sample_rate(),
        ),
        info: info(bytes, 1),
    }))
}

impl PreparedModule for Stretch {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        self.ring.reset();
        let voices = self.ages.len();
        for (i, age) in self.ages.iter_mut().enumerate() {
            *age = i * self.window.len() / voices;
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        let mut sum = 0.0;
        let mut norm = 0.0;
        for (age, &offset) in self.ages.iter_mut().zip(&self.offsets) {
            let w = self.window[*age];
            sum += w * self.ring.ago(offset);
            norm += w;
            *age += 1;
            if *age == self.window.len() {
                *age = 0;
            }
        }
        self.ring.push(finite(x));
        finite(sum / norm.max(1e-6) * self.gain)
    }
}
