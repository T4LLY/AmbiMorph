//! Control-side RT60 approximation. Runtime filters are fixed and contractive.
use crate::biquad::{Biquad, Coeff};
use crate::diffusion::amplitude_loss;
use reverb_parameters::MAX_DECAY_POINTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DecayPoint {
    pub shape: Shape,
    pub frequency: f32,
    pub ratio: f32,
    pub q: f32,
    pub bypass: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DecayCurve {
    pub seconds: f32,
    pub points: Vec<DecayPoint>,
}

impl DecayCurve {
    pub fn flat(seconds: f32) -> Self {
        Self {
            seconds,
            points: Vec::new(),
        }
    }

    pub fn valid(&self, rate: f32) -> bool {
        (44_100.0..=192_000.0).contains(&rate)
            && (0.1..=120.0).contains(&self.seconds)
            && self.points.len() <= MAX_DECAY_POINTS
            && self.points.iter().all(|p| {
                (20.0..=20_000.0).contains(&p.frequency)
                    && p.frequency < rate * 0.5
                    && (0.01..=10.0).contains(&p.ratio)
                    && (0.1..=20.0).contains(&p.q)
            })
    }

    /// Experimental curve interpretation: cascade of RBJ magnitude responses
    /// in RT60-ratio space. The requested seconds are limited to normal RT60.
    pub fn target_seconds(&self, rate: f32, frequency: f32) -> Option<f32> {
        if !self.valid(rate) || !(0.0..=rate * 0.5).contains(&frequency) {
            return None;
        }
        let x = (std::f64::consts::TAU * f64::from(frequency / rate)).cos();
        let mut seconds = f64::from(self.seconds);
        for p in self.points.iter().filter(|p| !p.bypass) {
            let c = Coeff::new(*p, rate, f64::from(p.ratio))?;
            seconds *= c.magnitude(x);
        }
        Some(seconds.min(120.0) as f32)
    }
}

#[derive(Debug)]
pub(crate) struct LineDecay {
    gain: f32,
    sections: Vec<Biquad>,
    // Control-side diagnostics: conservative attenuation introduced by safety.
    pub(crate) compensation: f32,
}

impl LineDecay {
    pub(crate) fn new(curve: &DecayCurve, samples: usize, rate: f32) -> Option<Self> {
        if !curve.valid(rate) {
            return None;
        }
        let base = amplitude_loss(samples, rate, curve.seconds);
        let mut bound = f64::from(base);
        let mut sections = Vec::new();
        for p in curve.points.iter().filter(|p| !p.bypass && p.ratio != 1.0) {
            let target = (curve.seconds * p.ratio).min(120.0);
            let gain = f64::from(amplitude_loss(samples, rate, target)) / f64::from(base);
            // Underflow at extreme settings is rejected, not converted to NaN.
            if !gain.is_finite() || gain <= 0.0 {
                return None;
            }
            let c = Coeff::new(*p, rate, gain)?;
            bound *= c.upper_bound()?;
            sections.push(Biquad::new(c));
        }
        let limit = f64::from(amplitude_loss(samples, rate, 120.0));
        let compensation = if bound > limit {
            (limit / bound * (1.0 - 1e-6)) as f32
        } else {
            1.0
        };
        Some(Self {
            gain: base * compensation,
            sections,
            compensation,
        })
    }

    pub(crate) fn tick(&mut self, mut x: f32) -> f32 {
        x *= self.gain;
        for section in &mut self.sections {
            x = section.tick(x);
        }
        x
    }

    pub(crate) fn reset(&mut self) {
        for section in &mut self.sections {
            section.reset();
        }
    }
}
