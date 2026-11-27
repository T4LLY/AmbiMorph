//! Experimental freeze control for flat-decay Matrix networks only.
//! No gain is inferred from silence; the per-step energy budget is bounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreezeMode {
    Off,
    Static,
    Dynamic,
}

#[derive(Clone, Copy, Debug)]
pub struct FreezeSettings {
    pub mode: FreezeMode,
    /// Fraction of external injection admitted into the existing energy budget.
    pub input_blend: f32,
    /// Fractional amplitude loss per main-delay circulation, not per second.
    pub leakage: f32,
    /// Dynamic rotation phase increment in radians per processing step.
    pub evolution: f32,
    /// Explicit upper limit for dynamic energy restoration (>= 1). The
    /// existing removed-energy budget is still an absolute upper bound.
    pub max_restore_gain: f32,
    pub transition_samples: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreezeError {
    InvalidParameter,
    UnsupportedNetwork,
    IncompatibleChain,
    TransitionBusy,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Freeze {
    settings: FreezeSettings,
    amount: f32,
    step: f32,
    remaining: u32,
    phase: f32,
}

impl Freeze {
    pub(crate) fn new() -> Self {
        Self {
            settings: FreezeSettings {
                mode: FreezeMode::Off,
                input_blend: 0.0,
                leakage: 0.0,
                evolution: 0.0,
                max_restore_gain: 1.0,
                transition_samples: 1,
            },
            amount: 0.0,
            step: 0.0,
            remaining: 0,
            phase: 0.0,
        }
    }

    pub(crate) fn set(&mut self, settings: FreezeSettings) -> Result<(), FreezeError> {
        if !(0.0..=1.0).contains(&settings.input_blend)
            || !(0.0..=1.0).contains(&settings.leakage)
            || !(0.0..=std::f32::consts::PI).contains(&settings.evolution)
            || !settings.max_restore_gain.is_finite()
            || settings.max_restore_gain < 1.0
            || settings.transition_samples == 0
            || (settings.mode == FreezeMode::Static && settings.input_blend != 0.0)
        {
            return Err(FreezeError::InvalidParameter);
        }
        if self.remaining != 0 || (self.amount != 0.0 && settings.mode != FreezeMode::Off) {
            return Err(FreezeError::TransitionBusy);
        }
        let target = if settings.mode == FreezeMode::Off {
            0.0
        } else {
            1.0
        };
        self.remaining = settings.transition_samples;
        self.step = (target - self.amount) / self.remaining as f32;
        if settings.mode != FreezeMode::Off {
            self.phase = 0.0;
            self.settings = settings;
        }
        Ok(())
    }

    pub(crate) fn active(&self) -> bool {
        self.amount > 0.0 || self.remaining > 0
    }
    pub(crate) fn amount(&self) -> f32 {
        self.amount
    }
    pub(crate) fn tick(&mut self) {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.amount = (self.amount + self.step).clamp(0.0, 1.0);
            if self.remaining == 0 {
                self.amount = if self.step < 0.0 {
                    0.0
                } else if self.step > 0.0 {
                    1.0
                } else {
                    self.amount
                };
            }
        }
    }

    pub(crate) fn decay_mix(&self, dry: f32, decayed: f32) -> f32 {
        if self.amount == 0.0 {
            decayed
        } else {
            decayed * (1.0 - self.amount) + dry * self.amount * (1.0 - self.settings.leakage)
        }
    }

    pub(crate) fn rotate(&mut self, values: &mut [f32]) {
        if self.amount == 0.0 || self.settings.mode != FreezeMode::Dynamic {
            return;
        }
        if self.settings.evolution == 0.0 {
            return;
        }
        self.phase = (self.phase + self.settings.evolution).rem_euclid(std::f32::consts::TAU);
        let (s, c) = (self.phase.sin() * self.amount).sin_cos();
        for pair in values.chunks_exact_mut(2) {
            let a = pair[0];
            let b = pair[1];
            pair[0] = c * a - s * b;
            pair[1] = s * a + c * b;
        }
    }

    pub(crate) fn add_input(&self, feedback: &mut [f32], injection: &[f32], read: &[f32]) {
        if self.amount == 0.0 {
            for (v, x) in feedback.iter_mut().zip(injection) {
                *v += x;
            }
            return;
        }
        // Freeze contribution cannot add more energy than the samples removed
        // from the delay lines. Normal injection is added separately on ramps.
        let mix = self.settings.input_blend * self.amount;
        for (v, x) in feedback.iter_mut().zip(injection) {
            *v += x * mix;
        }
        let loss = 1.0 - f64::from(self.settings.leakage * self.amount);
        let budget = energy(read) * loss * loss;
        let actual = energy(feedback);
        if actual.is_finite() && actual > 0.0 {
            let maximum = if self.settings.mode == FreezeMode::Dynamic {
                1.0 + f64::from(self.amount) * (f64::from(self.settings.max_restore_gain) - 1.0)
            } else {
                1.0
            };
            let gain = (budget / actual).sqrt().min(maximum);
            if gain != 1.0 {
                for v in feedback.iter_mut() {
                    *v = (f64::from(*v) * gain) as f32;
                }
            }
        }
        for (v, x) in feedback.iter_mut().zip(injection) {
            *v += x * (1.0 - self.amount);
        }
    }
}

pub(crate) fn energy(values: &[f32]) -> f64 {
    values.iter().map(|&v| f64::from(v) * f64::from(v)).sum()
}
