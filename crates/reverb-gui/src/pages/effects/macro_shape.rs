//! Derived multi-parameter controls. Shape is an edit operation, not saved state.
use reverb_core::module::ModuleDefinition;
use reverb_effects::{Effect, Texture};
use reverb_engine::chains::ChainDefinition;

struct Mapping {
    target: Option<f32>,
    sum: f32,
    count: usize,
}

impl Mapping {
    fn float(&mut self, value: &mut f32, low: f32, high: f32) {
        self.sum += ((*value - low) / (high - low)).clamp(0.0, 1.0);
        self.count += 1;
        if let Some(target) = self.target {
            *value = if target == 0.0 {
                low
            } else if target == 1.0 {
                high
            } else {
                (low + (high - low) * target).clamp(low.min(high), low.max(high))
            };
        }
    }

    fn integer(&mut self, value: &mut usize, low: usize, high: usize) {
        let mut x = *value as f32;
        self.float(&mut x, low as f32, high as f32);
        if self.target.is_some() {
            *value = x.round() as usize;
        }
    }

    fn texture(&mut self, texture: &mut Texture) {
        match texture {
            Texture::Cloud {
                smear_ms,
                diffusion,
                ..
            }
            | Texture::Cross {
                smear_ms,
                diffusion,
                ..
            } => {
                self.float(smear_ms, 5.0, 250.0);
                self.float(diffusion, 0.1, 0.9);
            }
            Texture::Bloom { rise_ms, density } => {
                self.float(rise_ms, 20.0, 500.0);
                self.integer(density, 8, 128);
            }
            Texture::DualTank { size, balance, .. } => {
                self.float(size, 0.5, 2.0);
                self.float(balance, 0.0, 1.0);
            }
            Texture::Organic {
                depth_ms, rate_hz, ..
            } => {
                self.float(depth_ms, 0.05, 5.0);
                self.float(rate_hz, 0.02, 3.0);
            }
            Texture::SlowDrift { depth_hz, rate_hz } => {
                self.float(depth_hz, 0.0, 5.0);
                self.float(rate_hz, 0.02, 2.0);
            }
            Texture::Resonance {
                decay_s, amount, ..
            } => {
                self.float(decay_s, 0.05, 4.0);
                self.float(amount, 0.0, 1.0);
            }
            Texture::Swell {
                rise_ms, amount, ..
            } => {
                self.float(rise_ms, 20.0, 2000.0);
                self.float(amount, 0.0, 1.0);
            }
            Texture::Infinite {
                size_ms, sustain, ..
            } => {
                self.float(size_ms, 20.0, 250.0);
                self.float(sustain, 0.0, 1.0);
            }
            Texture::Spatial { rate_hz, depth } => {
                self.float(rate_hz, 0.02, 3.0);
                self.float(depth, 0.0, 1.0);
            }
            Texture::DarkVelvet {
                smear_ms, color_hz, ..
            } => {
                self.float(smear_ms, 5.0, 250.0);
                self.float(color_hz, 12000.0, 100.0);
            }
            Texture::Softener { attack_ms, amount } => {
                self.float(attack_ms, 0.1, 30.0);
                self.float(amount, 0.0, 1.0);
            }
            Texture::Granular {
                grain_ms,
                jitter_ms,
                ..
            }
            | Texture::Reverse {
                grain_ms,
                jitter_ms,
                ..
            } => {
                self.float(grain_ms, 20.0, 300.0);
                self.float(jitter_ms, 0.0, 500.0);
            }
            Texture::Spectral {
                radius,
                persistence,
                ..
            } => {
                self.integer(radius, 1, 32);
                self.float(persistence, 0.0, 0.98);
            }
            Texture::Stretch {
                grain_ms, factor, ..
            } => {
                self.float(grain_ms, 20.0, 300.0);
                self.float(factor, 1.0, 4.0);
            }
            Texture::Body { drive, color_hz } => {
                self.float(drive, 1.0, 8.0);
                self.float(color_hz, 12000.0, 100.0);
            }
            Texture::MultiTap { smear_ms, density } => {
                self.float(smear_ms, 5.0, 250.0);
                self.integer(density, 8, 128);
            }
            Texture::Multiband {
                smear_ms,
                high_ratio,
                ..
            } => {
                self.float(smear_ms, 5.0, 250.0);
                self.float(high_ratio, 0.1, 2.0);
            }
            Texture::Halo {
                grain_ms, cents, ..
            } => {
                self.float(grain_ms, 20.0, 300.0);
                self.float(cents, 0.0, 1200.0);
            }
        }
    }
}

pub(super) fn amount(chain: &ChainDefinition, ids: &[&str]) -> Option<f32> {
    let mut mapping = Mapping {
        target: None,
        sum: 0.0,
        count: 0,
    };
    for slot in &chain.modules {
        if !slot.bypass
            && ids.contains(&slot.effect.id())
            && let Effect::Texture(texture) = &slot.effect
        {
            let mut copy = *texture;
            mapping.texture(&mut copy);
        }
    }
    (mapping.count > 0).then(|| mapping.sum / mapping.count as f32)
}

pub(super) fn set(chain: &mut ChainDefinition, ids: &[&str], target: f32) {
    if !target.is_finite() {
        return;
    }
    let mut mapping = Mapping {
        target: Some(target.clamp(0.0, 1.0)),
        sum: 0.0,
        count: 0,
    };
    for slot in &mut chain.modules {
        if !slot.bypass
            && ids.contains(&slot.effect.id())
            && let Effect::Texture(texture) = &mut slot.effect
        {
            mapping.texture(texture);
        }
    }
}
