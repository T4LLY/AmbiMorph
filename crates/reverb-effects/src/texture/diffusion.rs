use super::{Texture, count, finite, info, overlap_gain, range, samples};
use crate::moving::ModDelay;
use crate::time::{AllPass, Fir};
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{PrepareError, PreparedInfo, PreparedModule};

struct LowPass {
    a: f32,
    z: f32,
}
impl LowPass {
    fn new(hz: f32, rate: f32) -> Self {
        Self {
            a: 1.0 - (-std::f32::consts::TAU * hz / rate).exp(),
            z: 0.0,
        }
    }
    fn tick(&mut self, x: f32) -> f32 {
        self.z = finite(self.z + self.a * (x - self.z));
        self.z
    }
}

enum State {
    Cloud(Vec<AllPass>),
    Taps(Fir, Option<LowPass>),
    Organic(Vec<ModDelay>, f32),
    Multiband(LowPass, Vec<AllPass>, Vec<AllPass>),
    Body(LowPass, f32),
    Softener {
        low: LowPass,
        envelope: f32,
        release: f32,
        amount: f32,
    },
}
struct Processor {
    state: State,
    info: PreparedInfo,
}
fn cascade(
    ms: f32,
    stages: usize,
    a: f32,
    rate: f32,
    channel: u32,
) -> Result<Vec<AllPass>, PrepareError> {
    (0..stages)
        .map(|i| {
            // Incommensurate delays with a controlled total time scale.
            let position = (i * 37 + channel as usize * 19) % 101;
            let length = ms / stages as f32 * (0.57 + 0.86 * (position as f32 / 100.0));
            AllPass::new(samples(length, rate), if i % 2 == 0 { a } else { -a }, rate)
        })
        .collect()
}
fn pass(v: &mut [AllPass], x: f32) -> f32 {
    v.iter_mut().fold(x, |x, a| a.tick(x))
}
fn pass_bytes(v: &[AllPass]) -> usize {
    std::mem::size_of_val(v) + v.iter().map(AllPass::bytes).sum::<usize>()
}

// Deterministic jittered sparse taps, with a raised-sine envelope for Bloom.
fn taps(
    ms: f32,
    density: usize,
    rate: f32,
    bloom: bool,
    channel: u32,
) -> Result<Fir, PrepareError> {
    let length = samples(ms, rate);
    let mut seed = 0x1234_5678_u32 ^ channel.wrapping_mul(0x9e37_79b9);
    let mut signs = seed ^ 0x85eb_ca6b;
    let mut values: Vec<(usize, f32)> = Vec::with_capacity(density);
    for i in 0..density {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let frac = (i as f32 + (seed >> 8) as f32 / 16777216.0) / density as f32;
        let gain = if bloom {
            (std::f32::consts::PI * frac).sin()
        } else {
            (-2.0 * frac).exp()
        };
        signs = signs.wrapping_mul(1664525).wrapping_add(1013904223);
        let sign = if (signs & 0x8000_0000) != 0 {
            -1.0
        } else {
            1.0
        };
        let delay = (frac * length as f32).round() as usize;
        // Quantization can put adjacent taps on the same sample. Normalize
        // the actual impulse response, not the pre-quantized coefficients.
        if let Some((last, g)) = values.last_mut()
            && *last == delay
        {
            *g += gain * sign;
        } else {
            values.push((delay, gain * sign));
        }
    }
    // Unit impulse energy for sparse, signed diffusion, not unity DC gain.
    let norm = values.iter().map(|(_, x)| x * x).sum::<f32>().sqrt();
    for (_, g) in &mut values {
        *g /= norm.max(1e-6);
    }
    Fir::new(values, rate)
}

pub(super) fn prepare(
    t: &Texture,
    spec: PrepareSpec,
    channel: u32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let rate = spec.sample_rate();
    let state = match *t {
        Texture::Cloud {
            smear_ms,
            stages,
            diffusion,
        } => State::Cloud(cascade(
            range(smear_ms, 5.0, 250.0)?,
            count(stages, 2, 8)?,
            range(diffusion, 0.1, 0.9)?,
            rate,
            channel,
        )?),
        Texture::Bloom { rise_ms, density } => State::Taps(
            taps(
                range(rise_ms, 20.0, 500.0)? * 2.0,
                count(density, 8, 128)?,
                rate,
                true,
                channel,
            )?,
            None,
        ),
        Texture::DarkVelvet {
            smear_ms,
            density,
            color_hz,
        } => State::Taps(
            taps(
                range(smear_ms, 5.0, 250.0)?,
                count(density, 8, 128)?,
                rate,
                false,
                channel,
            )?,
            Some(LowPass::new(range(color_hz, 100.0, 12000.0)?, rate)),
        ),
        Texture::MultiTap { smear_ms, density } => State::Taps(
            taps(
                range(smear_ms, 5.0, 250.0)?,
                count(density, 8, 128)?,
                rate,
                false,
                0,
            )?,
            None,
        ),
        Texture::Organic {
            depth_ms,
            rate_hz,
            voices,
        } => {
            let depth = range(depth_ms, 0.05, 5.0)? * rate / 1000.0;
            let hz = range(rate_hz, 0.02, 3.0)?;
            let voices = count(voices, 2, 16)?;
            State::Organic(
                (0..voices)
                    .map(|i| {
                        ModDelay::new(
                            depth * (1.5 + i as f32 * 0.17) + 2.0,
                            depth,
                            hz * (0.63 + i as f32 * 0.19),
                            rate,
                        )
                        .map(|delay| {
                            let phase = std::f32::consts::TAU * i as f32 / voices as f32
                                + channel as f32 * std::f32::consts::FRAC_PI_2;
                            delay.with_phase(phase)
                        })
                    })
                    .collect::<Result<_, _>>()?,
                overlap_gain(voices as f32, depth * 1000.0 / rate),
            )
        }
        Texture::Multiband {
            smear_ms,
            crossover_hz,
            high_ratio,
        } => {
            let ms = range(smear_ms, 5.0, 250.0)?;
            State::Multiband(
                LowPass::new(range(crossover_hz, 100.0, 10000.0)?, rate),
                cascade(ms, 6, 0.7, rate, channel)?,
                cascade(ms * range(high_ratio, 0.1, 2.0)?, 4, 0.65, rate, channel)?,
            )
        }
        Texture::Body { drive, color_hz } => State::Body(
            LowPass::new(range(color_hz, 100.0, 12000.0)?, rate),
            range(drive, 1.0, 8.0)?,
        ),
        Texture::Softener { attack_ms, amount } => {
            let ms = range(attack_ms, 0.1, 30.0)?;
            State::Softener {
                low: LowPass::new(1000.0 / (std::f32::consts::TAU * ms), rate),
                envelope: 0.0,
                release: (-1.0 / (0.03 * rate)).exp(),
                amount: range(amount, 0.0, 1.0)?,
            }
        }
        _ => return Err(PrepareError::UnsupportedConfiguration),
    };
    let bytes = match &state {
        State::Cloud(v) => pass_bytes(v),
        State::Taps(v, _) => v.bytes(),
        State::Organic(v, _) => {
            std::mem::size_of_val(v.as_slice()) + v.iter().map(ModDelay::bytes).sum::<usize>()
        }
        State::Multiband(_, a, b) => pass_bytes(a) + pass_bytes(b),
        _ => 0,
    };
    Ok(Box::new(Processor {
        state,
        info: info(bytes + std::mem::size_of::<Processor>(), 0),
    }))
}
impl PreparedModule for Processor {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        match &mut self.state {
            State::Cloud(v) => v.iter_mut().for_each(AllPass::reset),
            State::Taps(v, low) => {
                v.reset();
                if let Some(low) = low {
                    low.z = 0.0;
                }
            }
            State::Organic(v, _) => v.iter_mut().for_each(ModDelay::reset),
            State::Multiband(low, a, b) => {
                low.z = 0.0;
                a.iter_mut().chain(b).for_each(AllPass::reset);
            }
            State::Body(low, _) => low.z = 0.0,
            State::Softener { low, envelope, .. } => {
                low.z = 0.0;
                *envelope = 0.0;
            }
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        let x = finite(x);
        finite(match &mut self.state {
            State::Cloud(v) => pass(v, x),
            State::Taps(v, low) => {
                let y = v.tick(x);
                low.as_mut().map_or(y, |l| l.tick(y))
            }
            State::Organic(v, gain) => {
                v.iter_mut().map(|d| d.tick(x)).sum::<f32>() * *gain / v.len() as f32
            }
            State::Multiband(low, a, b) => {
                let l = low.tick(x);
                pass(a, l) + pass(b, x - l)
            }
            State::Body(low, drive) => {
                let l = low.tick(x);
                (l * *drive).tanh() / drive.tanh() + x - l
            }
            State::Softener {
                low,
                envelope,
                release,
                amount,
            } => {
                let l = low.tick(x);
                let peak = x.abs();
                let transient = ((peak - *envelope) / peak.max(1e-6)).clamp(0.0, 1.0);
                *envelope = finite((*envelope * *release).max(peak));
                x + (l - x) * transient * *amount
            }
        })
    }
}
