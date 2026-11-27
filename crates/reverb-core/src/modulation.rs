//! Experimental source primitives. Routing/target safety and host sync are
//! deliberately separate from source generation. No unused source is ticked
//! by the network; time-varying feedback is not certified in this phase.
use crate::delay::Random;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Triangle,
    SampleHold,
    SmoothRandom,
    RandomWalk,
    Envelope,
}

#[derive(Debug)]
pub struct Source {
    kind: Waveform,
    phase: f32,
    increment: f32,
    rng: Random,
    previous: f32,
    next: f32,
    envelope: f32,
    control_hz: f32,
    attack: f32,
    release: f32,
}

impl Source {
    pub fn new(
        kind: Waveform,
        rate_hz: f32,
        control_hz: f32,
        seed: u64,
        attack_seconds: f32,
        release_seconds: f32,
    ) -> Option<Self> {
        if !(0.001..=20.0).contains(&rate_hz)
            || !control_hz.is_finite()
            || control_hz < 2.0 * rate_hz
            || !attack_seconds.is_finite()
            || attack_seconds <= 0.0
            || !release_seconds.is_finite()
            || release_seconds <= 0.0
        {
            return None;
        }
        let mut rng = Random(seed);
        let previous = rng.unit() * 2.0 - 1.0;
        let next = rng.unit() * 2.0 - 1.0;
        Some(Self {
            kind,
            phase: 0.0,
            increment: rate_hz / control_hz,
            rng,
            previous,
            next,
            envelope: 0.0,
            control_hz,
            attack: (-1.0 / (attack_seconds * control_hz)).exp(),
            release: (-1.0 / (release_seconds * control_hz)).exp(),
        })
    }

    /// Supply host tempo explicitly; no assumption about transport position.
    pub fn set_tempo(&mut self, bpm: f32, beats_per_cycle: f32) -> bool {
        let hz = bpm / (60.0 * beats_per_cycle);
        if !(0.001..=20.0).contains(&hz) || hz * 2.0 > self.control_hz {
            return false;
        }
        self.increment = hz / self.control_hz;
        true
    }

    /// One value per control tick, reusable by multiple future destinations.
    pub fn tick(&mut self, input_peak: f32) -> f32 {
        let value = match self.kind {
            Waveform::Sine => (self.phase * std::f32::consts::TAU).sin(),
            Waveform::Triangle => 1.0 - 4.0 * (self.phase - 0.5).abs(),
            Waveform::SampleHold => self.previous,
            Waveform::SmoothRandom | Waveform::RandomWalk => {
                let t = self.phase * self.phase * (3.0 - 2.0 * self.phase);
                self.previous + (self.next - self.previous) * t
            }
            Waveform::Envelope => {
                let target = if input_peak.is_finite() {
                    input_peak.abs().min(1.0)
                } else {
                    0.0
                };
                let c = if target > self.envelope {
                    self.attack
                } else {
                    self.release
                };
                self.envelope = target + c * (self.envelope - target);
                self.envelope
            }
        };
        self.phase += self.increment;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.previous = self.next;
            let random = self.rng.unit() * 2.0 - 1.0;
            self.next = if self.kind == Waveform::RandomWalk {
                (self.previous + random * 0.25).clamp(-1.0, 1.0)
            } else {
                random
            };
        }
        value
    }
}
