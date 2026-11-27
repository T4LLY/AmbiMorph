//! Joint-channel processors, used only outside the certified feedback path.
use super::tank::DualTank;
use super::{Texture, finite, info, range, samples};
use crate::Effect;
use crate::time::AllPass;
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{ModuleDefinition, PrepareError, PreparedInfo, PreparedModule};

/// Explicitly supported feed-forward parameters. Offsets are fractions of
/// the already validated preparation range; no feedback parameter is exposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StereoParameter {
    DriftRate,
    DriftDepth,
    CrossCoupling,
    TankBalance,
}

impl StereoParameter {
    pub const COUNT: usize = 4;
    pub const fn index(self) -> usize {
        self as usize
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::DriftRate => "Spatial Drift rate",
            Self::DriftDepth => "Spatial Drift depth",
            Self::CrossCoupling => "Cross Diffusion coupling",
            Self::TankBalance => "Dual Tank balance",
        }
    }
    pub fn for_effect(effect: &Effect) -> &'static [Self] {
        match effect {
            Effect::Texture(Texture::Spatial { .. }) => &[Self::DriftRate, Self::DriftDepth],
            Effect::Texture(Texture::Cross { .. }) => &[Self::CrossCoupling],
            Effect::Texture(Texture::DualTank { .. }) => &[Self::TankBalance],
            _ => &[],
        }
    }
}

/// Prepared stereo effect; scalar modules retain independent channel state.
pub struct StereoEffect {
    state: State,
    info: PreparedInfo,
}

enum State {
    Mono([Box<dyn PreparedModule>; 2]),
    Tank(Box<DualTank>),
    Drift {
        phase: f32,
        step: f32,
        step_min: f32,
        step_max: f32,
        depth: f32,
    },
    Cross {
        stages: Vec<[AllPass; 2]>,
        rotation: (f32, f32),
        coupling: f32,
    },
}

impl StereoEffect {
    pub fn prepare(effect: &Effect, spec: PrepareSpec) -> Result<Self, PrepareError> {
        let rate = spec.sample_rate();
        let state = match effect {
            Effect::Texture(Texture::Spatial { rate_hz, depth }) => State::Drift {
                phase: 0.0,
                step: std::f32::consts::TAU * range(*rate_hz, 0.02, 3.0)? / rate,
                step_min: std::f32::consts::TAU * 0.02 / rate,
                step_max: std::f32::consts::TAU * 3.0 / rate,
                depth: range(*depth, 0.0, 1.0)?,
            },
            Effect::Texture(Texture::Cross {
                smear_ms,
                diffusion,
                coupling,
            }) => {
                let ms = range(*smear_ms, 5.0, 250.0)?;
                let a = range(*diffusion, 0.1, 0.9)?;
                let angle = range(*coupling, 0.0, 1.0)? * std::f32::consts::FRAC_PI_4;
                let mut stages = Vec::with_capacity(4);
                for (l, r) in [(0.11, 0.17), (0.19, 0.23), (0.29, 0.37), (0.41, 0.53)] {
                    stages.push([
                        AllPass::new(samples(ms * l, rate), a, rate)?,
                        AllPass::new(samples(ms * r, rate), -a, rate)?,
                    ]);
                }
                State::Cross {
                    stages,
                    rotation: angle.sin_cos(),
                    coupling: *coupling,
                }
            }
            Effect::Texture(Texture::DualTank {
                short_s,
                long_s,
                size,
                balance,
            }) => State::Tank(Box::new(DualTank::prepare(
                spec, *short_s, *long_s, *size, *balance,
            )?)),
            Effect::Texture(texture) => State::Mono([
                texture.prepare_channel(spec, 0)?,
                texture.prepare_channel(spec, 1)?,
            ]),
            _ => State::Mono([effect.prepare(spec)?, effect.prepare(spec)?]),
        };
        let (bytes, delay) = match &state {
            State::Mono(channels) => (
                channels.iter().map(|p| p.info().memory_bytes).sum(),
                channels
                    .iter()
                    .map(|p| p.info().internal_delay_samples)
                    .max()
                    .unwrap_or(0),
            ),
            State::Cross { stages, .. } => (
                stages.capacity() * std::mem::size_of::<[AllPass; 2]>()
                    + stages.iter().flatten().map(AllPass::bytes).sum::<usize>(),
                0,
            ),
            State::Drift { .. } => (0, 0),
            State::Tank(tank) => (tank.info().memory_bytes, tank.info().internal_delay_samples),
        };
        Ok(Self {
            state,
            info: info(bytes + std::mem::size_of::<Self>(), delay),
        })
    }

    pub fn info(&self) -> PreparedInfo {
        self.info
    }

    pub fn reset(&mut self) {
        match &mut self.state {
            State::Mono(channels) => channels.iter_mut().for_each(|p| p.reset()),
            State::Drift { phase, .. } => *phase = 0.0,
            State::Tank(tank) => tank.reset(),
            State::Cross { stages, .. } => stages.iter_mut().flatten().for_each(AllPass::reset),
        }
    }

    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.process_modulated(input, [0.0; StereoParameter::COUNT])
    }

    /// Offsets are transient, not written into the prepared base values.
    pub fn process_modulated(
        &mut self,
        input: [f32; 2],
        offsets: [f32; StereoParameter::COUNT],
    ) -> [f32; 2] {
        let offset = |p: StereoParameter| finite(offsets[p.index()]);
        let mut x = input.map(finite);
        match &mut self.state {
            State::Mono(channels) => {
                x = [channels[0].process(x[0]), channels[1].process(x[1])];
            }
            State::Tank(tank) => {
                x = tank.process_modulated(x, offset(StereoParameter::TankBalance))
            }
            State::Drift {
                phase,
                step,
                step_min,
                step_max,
                depth,
            } => {
                // Rotation preserves instantaneous stereo energy, including mono inputs.
                let depth = (*depth + offset(StereoParameter::DriftDepth)).clamp(0.0, 1.0);
                let step = (*step + offset(StereoParameter::DriftRate) * (*step_max - *step_min))
                    .clamp(*step_min, *step_max);
                x = rotate(x, phase.sin() * depth * std::f32::consts::FRAC_PI_4);
                *phase = (*phase + step) % std::f32::consts::TAU;
            }
            State::Cross {
                stages,
                rotation,
                coupling,
            } => {
                let amount = offset(StereoParameter::CrossCoupling);
                let (s, c) = if amount == 0.0 {
                    *rotation
                } else {
                    ((*coupling + amount).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_4).sin_cos()
                };
                for (i, [l, r]) in stages.iter_mut().enumerate() {
                    x = [l.tick(x[0]), r.tick(x[1])];
                    let sine = if i % 2 == 0 { s } else { -s };
                    x = [c * x[0] - sine * x[1], sine * x[0] + c * x[1]];
                }
            }
        }
        x.map(finite)
    }
}

fn rotate([l, r]: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [c * l - s * r, s * l + c * r]
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;

    #[test]
    fn modulated_drift_preserves_energy_and_base_state() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let effect = Effect::Texture(Texture::Spatial {
            rate_hz: 0.2,
            depth: 0.0,
        });
        let mut plain = StereoEffect::prepare(&effect, spec).unwrap();
        let mut varied = StereoEffect::prepare(&effect, spec).unwrap();
        let mut offsets = [0.0; StereoParameter::COUNT];
        offsets[StereoParameter::DriftRate.index()] = 8.0;
        offsets[StereoParameter::DriftDepth.index()] = 8.0;
        let mut moved = false;
        for _ in 0..48_000 {
            let x = [0.4, 0.0];
            let a = plain.process(x);
            let b = varied.process_modulated(x, offsets);
            assert!((a[0] - x[0]).abs() < 1e-6 && a[1].abs() < 1e-6);
            assert!((b[0] * b[0] + b[1] * b[1] - 0.16).abs() < 1e-5);
            moved |= b[1].abs() > 0.1;
        }
        assert!(moved);
        varied.reset();
        plain.reset();
        for _ in 0..1000 {
            assert_eq!(plain.process([0.4, 0.0]), varied.process([0.4, 0.0]));
        }
    }
}
