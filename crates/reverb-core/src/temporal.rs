//! Input-side temporal shaping. All parameters are explicit trial settings;
//! the final mapping of Attack/Bloom/Tail Shape remains an approval item.
use crate::delay::Delay;

#[derive(Clone, Copy, Debug)]
pub struct InjectionTap {
    pub samples: usize,
    pub weight: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TemporalConfig {
    /// An empty list is a direct injection. A nonempty list shapes the
    /// network excitation continuously, not with an input-triggered envelope.
    pub taps: Vec<InjectionTap>,
}

impl TemporalConfig {
    /// A trial raised-sine injection kernel: attack controls time to peak;
    /// bloom controls the amount of delayed excitation mixed with direct input.
    /// This is not the final product parameter mapping or a tail-shape claim.
    pub fn trial_attack_bloom(
        rate: f32,
        attack_ms: f32,
        bloom: f32,
        tap_count: usize,
    ) -> Option<Self> {
        if !(44_100.0..=192_000.0).contains(&rate)
            || !(0.0..=2000.0).contains(&attack_ms)
            || !(0.0..=1.0).contains(&bloom)
            || !(2..=128).contains(&tap_count)
        {
            return None;
        }
        if attack_ms == 0.0 || bloom == 0.0 {
            return Some(Self::default());
        }
        let peak = rate * attack_ms / 1000.0;
        let mut taps = Vec::with_capacity(tap_count + 1);
        taps.push(InjectionTap {
            samples: 0,
            weight: 1.0 - bloom,
        });
        let mut sum = 0.0;
        for i in 0..tap_count {
            let t = (i as f32 + 0.5) / tap_count as f32;
            let weight = (std::f32::consts::PI * t).sin();
            sum += weight;
            taps.push(InjectionTap {
                samples: (2.0 * peak * t).round() as usize,
                weight,
            });
        }
        for tap in &mut taps[1..] {
            tap.weight *= bloom / sum;
        }
        Some(Self { taps })
    }
}

#[derive(Debug)]
pub(crate) struct Exciter {
    taps: Vec<InjectionTap>,
    history: Vec<[f32; 2]>,
    pos: usize,
}

impl Exciter {
    pub(crate) fn prepare(config: &TemporalConfig, rate: f32) -> Option<Self> {
        if config.taps.len() > 129
            || config
                .taps
                .iter()
                .any(|t| t.samples > (4.0 * rate).round() as usize || !t.weight.is_finite())
            || config.taps.iter().map(|t| t.weight.abs()).sum::<f32>() > 1.00001
        {
            return None;
        }
        let size = config
            .taps
            .iter()
            .map(|t| t.samples)
            .max()
            .map_or(0, |n| n + 1);
        Some(Self {
            taps: config.taps.clone(),
            history: vec![[0.0; 2]; size],
            pos: 0,
        })
    }

    pub(crate) fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.taps.is_empty() {
            return input;
        }
        self.history[self.pos] = input;
        let mut out = [0.0; 2];
        for tap in &self.taps {
            let x =
                self.history[(self.pos + self.history.len() - tap.samples) % self.history.len()];
            out[0] += x[0] * tap.weight;
            out[1] += x[1] * tap.weight;
        }
        self.pos = (self.pos + 1) % self.history.len();
        out
    }

    pub(crate) fn reset(&mut self) {
        self.history.fill([0.0; 2]);
        self.pos = 0;
    }
}

/// Stereo input diffusion, distinct from the feedback diffusion engine.
#[derive(Clone, Debug, Default)]
pub struct InputDiffusionConfig {
    pub stages: Vec<(usize, f32)>,
}

#[derive(Debug)]
pub(crate) struct InputDiffusion(Vec<([Delay; 2], f32)>);

impl InputDiffusion {
    pub(crate) fn prepare(config: &InputDiffusionConfig, rate: f32) -> Option<Self> {
        if config
            .stages
            .iter()
            .any(|&(n, a)| n == 0 || n > rate as usize || !a.is_finite() || a.abs() >= 1.0)
        {
            return None;
        }
        Some(Self(
            config
                .stages
                .iter()
                .map(|&(n, a)| ([Delay::new(n), Delay::new(n)], a))
                .collect(),
        ))
    }

    pub(crate) fn process(&mut self, mut input: [f32; 2]) -> [f32; 2] {
        for (delays, coefficient) in &mut self.0 {
            for (sample, delay) in input.iter_mut().zip(delays) {
                let old = delay.read();
                let state = *sample + *coefficient * old;
                delay.write(if state.is_subnormal() { 0.0 } else { state });
                *sample = old - *coefficient * state;
            }
        }
        input
    }

    pub(crate) fn reset(&mut self) {
        for (delays, _) in &mut self.0 {
            delays.iter_mut().for_each(Delay::reset);
        }
    }
}
