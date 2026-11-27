//! Only the prepared engine has runtime state. Fixed transforms are lossless
//! when decay is disabled; no arbitrary random feedback matrices are used.
use crate::delay::{Delay, MAX_LINES, Random};
use crate::mix_kernel::MixKernel;

#[derive(Clone, Debug)]
pub enum DiffusionConfig {
    Matrix,
    AllPass {
        coefficient: f32,
        delay_samples: [usize; MAX_LINES],
    },
    Scattering {
        seed: u64,
        stage_delays: Vec<[usize; MAX_LINES]>,
    },
}

#[derive(Debug)]
struct AllPass {
    coefficient: f32,
    delay: Delay,
    loss: f32,
}

impl AllPass {
    fn tick(&mut self, x: f32) -> f32 {
        // Exponential weighting of every delayed edge: A(z/r).
        let delayed = self.delay.read() * self.loss;
        let state = x + self.coefficient * delayed;
        self.delay
            .write(if state.is_subnormal() { 0.0 } else { state });
        delayed - self.coefficient * state
    }
}

#[derive(Debug)]
struct Stage {
    delays: Vec<Delay>,
    gains: Vec<f32>,
    signs: [f32; MAX_LINES],
}

#[derive(Debug)]
enum Engine {
    Matrix,
    AllPass(Vec<AllPass>),
    Scattering(Vec<Stage>),
}

#[derive(Debug)]
pub(crate) struct Diffuser(Engine, MixKernel);

pub(crate) fn amplitude_loss(samples: usize, rate: f32, rt60: f32) -> f32 {
    10.0_f32.powf(-3.0 * samples as f32 / (rate * rt60))
}

impl Diffuser {
    pub(crate) fn new(config: &DiffusionConfig, n: usize, rate: f32, rt60: f32) -> Option<Self> {
        let valid_delay = |d: usize| d > 0 && d <= rate as usize;
        let loss = |d| amplitude_loss(d, rate, rt60);
        let engine = match config {
            DiffusionConfig::Matrix => Engine::Matrix,
            DiffusionConfig::AllPass {
                coefficient,
                delay_samples,
            } => {
                if !coefficient.is_finite()
                    || coefficient.abs() >= 1.0
                    || !delay_samples[..n].iter().copied().all(valid_delay)
                {
                    return None;
                }
                Engine::AllPass(
                    delay_samples[..n]
                        .iter()
                        .map(|&d| AllPass {
                            coefficient: *coefficient,
                            delay: Delay::new(d),
                            loss: loss(d),
                        })
                        .collect(),
                )
            }
            DiffusionConfig::Scattering { seed, stage_delays } => {
                // Require a true time-scattering stage, not a renamed matrix.
                if stage_delays.is_empty()
                    || stage_delays
                        .iter()
                        .any(|d| !d[..n].iter().copied().all(valid_delay))
                {
                    return None;
                }
                let mut rng = Random(*seed);
                Engine::Scattering(
                    stage_delays
                        .iter()
                        .map(|d| Stage {
                            delays: d[..n].iter().map(|&v| Delay::new(v)).collect(),
                            gains: d[..n].iter().map(|&v| loss(v)).collect(),
                            signs: std::array::from_fn(
                                |_| if rng.unit() < 0.5 { -1.0 } else { 1.0 },
                            ),
                        })
                        .collect(),
                )
            }
        };
        Some(Self(engine, MixKernel::detect()))
    }

    pub(crate) fn process(&mut self, x: &mut [f32]) {
        match &mut self.0 {
            Engine::Matrix => self.1.mix(x),
            Engine::AllPass(filters) => {
                for (v, f) in x.iter_mut().zip(filters) {
                    *v = f.tick(*v);
                }
                self.1.mix(x);
            }
            Engine::Scattering(stages) => {
                self.1.mix(x);
                for stage in stages {
                    for (i, v) in x.iter_mut().enumerate() {
                        *v = stage.delays[i].tick(*v) * stage.gains[i] * stage.signs[i];
                    }
                    self.1.mix(x);
                }
            }
        }
    }

    pub(crate) fn kernel(&self) -> MixKernel {
        self.1
    }
    pub(crate) fn force_scalar(&mut self, scalar: bool) {
        self.1 = if scalar {
            MixKernel::Scalar
        } else {
            MixKernel::detect()
        };
    }

    pub(crate) fn reset(&mut self) {
        match &mut self.0 {
            Engine::Matrix => {}
            Engine::AllPass(filters) => filters.iter_mut().for_each(|f| f.delay.reset()),
            Engine::Scattering(stages) => stages
                .iter_mut()
                .for_each(|s| s.delays.iter_mut().for_each(Delay::reset)),
        }
    }

    #[cfg(test)]
    fn energy(&self) -> f64 {
        match &self.0 {
            Engine::Matrix => 0.0,
            Engine::AllPass(filters) => filters
                .iter()
                .map(|f| (1.0 - f64::from(f.coefficient).powi(2)) * f.delay.energy())
                .sum(),
            Engine::Scattering(stages) => stages
                .iter()
                .flat_map(|s| &s.delays)
                .map(Delay::energy)
                .sum(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nine_lossless_diffusers_conserve_stored_plus_output_energy() {
        for n in [4, 8, 16] {
            for config in [
                DiffusionConfig::Matrix,
                DiffusionConfig::AllPass {
                    coefficient: 0.65,
                    delay_samples: [31; MAX_LINES],
                },
                DiffusionConfig::Scattering {
                    seed: 42,
                    stage_delays: vec![[17; MAX_LINES], std::array::from_fn(|i| i + 3)],
                },
            ] {
                let mut engine = Diffuser::new(&config, n, 48_000.0, f32::INFINITY).unwrap();
                let mut emitted = 0.0;
                for i in 0..1000 {
                    let mut x = [0.0; MAX_LINES];
                    if i == 0 {
                        x[0] = 1.0;
                    }
                    engine.process(&mut x[..n]);
                    emitted += x[..n].iter().map(|&v| f64::from(v).powi(2)).sum::<f64>();
                    assert!((emitted + engine.energy() - 1.0).abs() < 2e-5);
                }
            }
        }
    }
}
