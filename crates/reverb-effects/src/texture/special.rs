//! Bounded feed-forward texture effects. No allocation in process or reset.
use super::{count, finite, info, range, samples};
use crate::time::Ring;
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{PrepareError, PreparedInfo, PreparedModule};
use std::f32::consts::{PI, TAU};

struct Drift {
    history: Ring,
    pairs: Vec<(usize, f32)>,
    phase: f64,
    lfo: f64,
    lfo_step: f64,
    shift_step: f64,
    info: PreparedInfo,
}

pub(super) fn drift(
    spec: PrepareSpec,
    depth_hz: f32,
    rate_hz: f32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let rate = spec.sample_rate();
    let depth = range(depth_hz, 0.0, 5.0)?;
    let speed = range(rate_hz, 0.02, 2.0)?;
    let half = 128;
    let pairs = (1..half)
        .step_by(2)
        .map(|k| {
            let f = k as f32;
            let window = 0.5 + 0.5 * (PI * f / half as f32).cos();
            (k, 2.0 * window / (PI * f))
        })
        .collect::<Vec<_>>();
    let bytes = 2 * half * 4
        + pairs.capacity() * std::mem::size_of::<(usize, f32)>()
        + std::mem::size_of::<Drift>();
    Ok(Box::new(Drift {
        history: Ring::new(2 * half),
        pairs,
        phase: 0.0,
        lfo: 0.0,
        lfo_step: f64::from(TAU) * f64::from(speed) / f64::from(rate),
        shift_step: f64::from(TAU) * f64::from(depth) / f64::from(rate),
        info: info(bytes, half),
    }))
}

impl PreparedModule for Drift {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        self.history.reset();
        self.phase = 0.0;
        self.lfo = 0.0;
    }
    fn process(&mut self, x: f32) -> f32 {
        let x = finite(x);
        let half = self.history.len() / 2;
        let i = self.history.ago(half);
        if self.shift_step == 0.0 {
            self.history.push(x);
            return i;
        }
        // The Hilbert kernel is antisymmetric: combine each +/- tap pair
        // before multiplying, with a shared history for I and Q.
        let q = self
            .pairs
            .iter()
            .map(|&(k, g)| g * (self.history.ago(half + k) - self.history.ago(half - k)))
            .sum::<f32>();
        self.history.push(x);
        let (s, c) = self.phase.sin_cos();
        self.phase =
            (self.phase + self.shift_step * self.lfo.sin()).rem_euclid(std::f64::consts::TAU);
        self.lfo = (self.lfo + self.lfo_step).rem_euclid(std::f64::consts::TAU);
        finite(i * c as f32 - q * s as f32)
    }
}

struct Partial {
    re: f32,
    im: f32,
    rotation: (f32, f32),
    weight: f32,
}
struct Resonance {
    partials: Vec<Partial>,
    pole: f32,
    amount: f32,
    info: PreparedInfo,
}

pub(super) fn resonance(
    spec: PrepareSpec,
    fundamental_hz: f32,
    decay_s: f32,
    amount: f32,
    harmonics: usize,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let rate = spec.sample_rate();
    let fundamental = range(fundamental_hz, 55.0, 880.0)?;
    let decay = range(decay_s, 0.05, 4.0)?;
    let amount = range(amount, 0.0, 1.0)?;
    let harmonics = count(harmonics, 1, 16)?;
    let norm = (1..=harmonics).map(|k| 1.0 / k as f32).sum::<f32>();
    let partials = (1..=harmonics)
        .map(|k| Partial {
            re: 0.0,
            im: 0.0,
            rotation: (TAU * fundamental * k as f32 / rate).sin_cos(),
            weight: 1.0 / (k as f32 * norm),
        })
        .collect::<Vec<_>>();
    let bytes = std::mem::size_of_val(partials.as_slice()) + std::mem::size_of::<Resonance>();
    Ok(Box::new(Resonance {
        partials,
        pole: (-3.0 * 10.0_f32.ln() / (decay * rate)).exp(),
        amount,
        info: info(bytes, 0),
    }))
}

impl PreparedModule for Resonance {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        for p in &mut self.partials {
            p.re = 0.0;
            p.im = 0.0;
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        let x = finite(x);
        let mut sum = 0.0;
        for p in &mut self.partials {
            let (s, c) = p.rotation;
            let re = self.pole * (c * p.re - s * p.im) + (1.0 - self.pole) * x;
            p.im = finite(self.pole * (s * p.re + c * p.im));
            p.re = finite(re);
            sum += p.re * p.weight;
        }
        finite(x * (1.0 - self.amount) + 2.0 * sum * self.amount)
    }
}

struct Swell {
    fast: f32,
    slow: f32,
    attack: f32,
    release: f32,
    amount: f32,
}

pub(super) fn swell(
    spec: PrepareSpec,
    rise_ms: f32,
    release_ms: f32,
    amount: f32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let rate = spec.sample_rate();
    let rise = range(rise_ms, 20.0, 2000.0)?;
    let release = range(release_ms, 20.0, 2000.0)?;
    Ok(Box::new(Swell {
        fast: 0.0,
        slow: 0.0,
        attack: (-1000.0 / (rise * rate)).exp(),
        release: (-1000.0 / (release * rate)).exp(),
        amount: range(amount, 0.0, 1.0)?,
    }))
}

impl PreparedModule for Swell {
    fn info(&self) -> PreparedInfo {
        info(std::mem::size_of::<Self>(), 0)
    }
    fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
    }
    fn process(&mut self, x: f32) -> f32 {
        let x = finite(x);
        self.fast = finite((self.fast * self.release).max(x.abs()));
        let a = if self.fast > self.slow {
            self.attack
        } else {
            self.release
        };
        self.slow = finite(a * self.slow + (1.0 - a) * self.fast);
        let gain = (self.slow / self.fast.max(1e-8)).clamp(0.0, 1.0);
        finite(x * (1.0 - self.amount + self.amount * gain * gain))
    }
}

struct Infinite {
    lines: [Ring; 4],
    sustain: f32,
    injection: f32,
    info: PreparedInfo,
}

pub(super) fn infinite(
    spec: PrepareSpec,
    size_ms: f32,
    sustain: f32,
    injection: f32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let size = range(size_ms, 20.0, 250.0)?;
    let sustain = range(sustain, 0.0, 1.0)?;
    let injection = range(injection, 0.05, 1.0)?;
    let lines = [0.43, 0.67, 0.89, 1.0].map(|r| Ring::new(samples(r * size, spec.sample_rate())));
    let bytes = lines.iter().map(|r| r.len() * 4).sum::<usize>() + std::mem::size_of::<Infinite>();
    Ok(Box::new(Infinite {
        lines,
        sustain,
        injection,
        info: info(bytes, 0),
    }))
}

// Unity below the knee; continuous bounded soft saturation above it.
fn limit(x: f32) -> f32 {
    let x = finite(x);
    let a = x.abs();
    if a <= 0.5 {
        x
    } else {
        (0.5 + 0.5 * (2.0 * (a - 0.5)).tanh()).copysign(x)
    }
}

impl PreparedModule for Infinite {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        self.lines.iter_mut().for_each(Ring::reset);
    }
    fn process(&mut self, x: f32) -> f32 {
        let [a, b, c, d] = self.lines.each_ref().map(|r| r.ago(r.len()));
        let mixed = [a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d];
        let input = finite(x).clamp(-1.0, 1.0) * self.injection * 0.5;
        for (line, feedback) in self.lines.iter_mut().zip(mixed) {
            line.push(limit(input + 0.5 * self.sustain * feedback));
        }
        0.25 * (a - b + c - d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::Fir;
    use reverb_core::audio::BusLayout;

    #[test]
    fn paired_hilbert_drift_matches_original_kernel() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let rate = spec.sample_rate();
        let mut fx = drift(spec, 2.0, 0.2).unwrap();
        let half = 128;
        let taps = (0..=2 * half)
            .filter_map(|i| {
                let k = i as isize - half as isize;
                if k % 2 == 0 {
                    None
                } else {
                    let k = k as f32;
                    let window = 0.5 + 0.5 * (PI * k / half as f32).cos();
                    Some((i, 2.0 * window / (PI * k)))
                }
            })
            .collect();
        let mut quadrature = Fir::new(taps, rate).unwrap();
        let mut dry = Ring::new(half);
        let (mut phase, mut lfo) = (0.0_f64, 0.0_f64);
        let shift_step = f64::from(TAU) * 2.0 / f64::from(rate);
        let lfo_step = f64::from(TAU) * f64::from(0.2_f32) / f64::from(rate);
        for sample in 0..96_000 {
            let x = (sample as f32 * 0.17).sin() * 0.25;
            let i = dry.ago(half);
            let q = quadrature.tick(x);
            dry.push(x);
            let (s, c) = phase.sin_cos();
            phase = (phase + shift_step * lfo.sin()).rem_euclid(std::f64::consts::TAU);
            lfo = (lfo + lfo_step).rem_euclid(std::f64::consts::TAU);
            let expected = finite(i * c as f32 - q * s as f32);
            assert!((fx.process(x) - expected).abs() < 2e-6);
        }
    }
}
