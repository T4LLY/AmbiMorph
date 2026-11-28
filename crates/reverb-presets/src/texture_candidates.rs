//! Trial texture recipes. Only explicit preset audition/apply uses these settings.
use crate::Settings;
use reverb_core::decay::{DecayPoint, Shape};
use reverb_effects::{Effect, Texture};
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_parameters::DiffusionEngine;

fn chain(effects: &[(Texture, f32)], mix: f32) -> ChainDefinition {
    ChainDefinition {
        modules: effects
            .iter()
            .map(|&(texture, mix)| EffectSlot {
                effect: Effect::Texture(texture),
                mix,
                bypass: false,
            })
            .collect(),
        mix,
        bypass: false,
    }
}

pub(super) fn audition(index: usize) -> Option<Settings> {
    let (decay, mix, size, high_ratio) = *[
        (5.0, 45.0, 1.2, 0.65),  // Soft Cloud
        (9.0, 50.0, 1.5, 0.55),  // Organic Fog
        (7.0, 50.0, 1.5, 0.45),  // Deep Bloom
        (6.0, 45.0, 1.2, 0.75),  // Liquid Space (Texture)
        (16.0, 55.0, 1.8, 0.65), // Lingering Mist
        (12.0, 50.0, 1.8, 0.25), // Velvet Abyss
        (8.0, 45.0, 1.4, 0.8),   // Dream Halo
    ]
    .get(index)?;
    let mut s = Settings::default();
    s.decay.seconds = decay;
    s.mix = mix;
    // Trial trims for the seven audition recipes only. No saved user preset
    // is rewritten, and this is not a loudness normalization guarantee.
    s.input_gain_db = [3.0, 3.0, 3.0, 6.0, 0.0, 3.0, 3.0][index];
    s.network.delays.size = size;
    s.network.engine = DiffusionEngine::AllPass;
    s.decay.points.push(DecayPoint {
        shape: Shape::HighShelf,
        frequency: 4000.0,
        ratio: high_ratio,
        q: 0.707,
        bypass: false,
    });
    let cloud = |smear_ms, diffusion| Texture::Cloud {
        smear_ms,
        stages: 6,
        diffusion,
    };
    let bloom = |rise_ms| Texture::Bloom {
        rise_ms,
        density: 96,
    };
    let organic = |depth_ms, rate_hz| Texture::Organic {
        depth_ms,
        rate_hz,
        voices: 6,
    };
    let velvet = |smear_ms, color_hz| Texture::DarkVelvet {
        smear_ms,
        density: 80,
        color_hz,
    };
    let grain = |grain_ms, jitter_ms, cents| Texture::Granular {
        grain_ms,
        jitter_ms,
        cents,
        voices: 8,
    };
    let cross = |smear_ms| Texture::Cross {
        smear_ms,
        diffusion: 0.65,
        coupling: 0.7,
    };
    let mist = |persistence| Texture::Spectral {
        block: 2048,
        radius: 3,
        persistence,
    };
    let halo = |cents| Texture::Halo {
        grain_ms: 120.0,
        cents,
        voices: 6,
    };
    let spatial = Texture::Spatial {
        rate_hz: 0.12,
        depth: 0.45,
    };
    let body = Texture::Body {
        drive: 1.6,
        color_hz: 1100.0,
    };
    let soft = Texture::Softener {
        attack_ms: 4.0,
        amount: 0.65,
    };
    let pre = match index {
        0 => chain(
            &[
                (soft, 0.65),
                (cloud(120.0, 0.72), 1.0),
                (bloom(140.0), 0.75),
            ],
            1.0,
        ),
        1 => chain(&[(cloud(180.0, 0.75), 1.0), (bloom(220.0), 0.75)], 1.0),
        2 => chain(
            &[(soft, 0.8), (cloud(140.0, 0.72), 1.0), (bloom(380.0), 0.95)],
            1.0,
        ),
        3 => chain(&[(cloud(95.0, 0.65), 1.0), (organic(2.2, 0.35), 0.65)], 1.0),
        4 => chain(&[(cloud(170.0, 0.75), 1.0), (bloom(280.0), 0.8)], 1.0),
        5 => chain(
            &[(velvet(170.0, 1800.0), 0.85), (cloud(190.0, 0.72), 1.0)],
            1.0,
        ),
        6 => chain(&[(cloud(120.0, 0.72), 1.0), (bloom(180.0), 0.7)], 1.0),
        _ => return None,
    };
    let post = match index {
        0 => chain(&[(organic(0.9, 0.15), 0.45), (cross(70.0), 1.0)], 1.0),
        1 => chain(
            &[
                (organic(2.5, 0.18), 0.7),
                (cross(110.0), 1.0),
                (spatial, 0.5),
            ],
            1.0,
        ),
        2 => chain(&[(velvet(110.0, 3200.0), 0.5), (body, 0.4)], 1.0),
        3 => chain(
            &[
                (organic(3.5, 0.55), 0.75),
                (spatial, 0.75),
                (cross(90.0), 1.0),
            ],
            1.0,
        ),
        4 => chain(&[(mist(0.95), 0.75), (cross(100.0), 1.0)], 1.0),
        5 => chain(
            &[
                (velvet(110.0, 1500.0), 0.65),
                (body, 0.5),
                (cross(110.0), 1.0),
            ],
            1.0,
        ),
        6 => chain(&[(halo(12.0), 0.7), (cross(90.0), 1.0)], 1.0),
        _ => return None,
    };
    s.chains.pre = Some(0);
    s.chains.post = Some(1);
    s.chains.definitions.extend([pre, post]);
    let parallel = match index {
        1 => Some(chain(
            &[(grain(170.0, 140.0, 9.0), 1.0), (cross(90.0), 0.7)],
            0.18,
        )),
        4 => Some(chain(
            &[(grain(220.0, 180.0, 5.0), 1.0), (mist(0.96), 1.0)],
            0.15,
        )),
        6 => Some(chain(
            &[(halo(1200.0), 1.0), (cloud(140.0, 0.72), 0.8)],
            0.12,
        )),
        _ => None,
    };
    if let Some(parallel) = parallel {
        s.chains.parallel = Some(s.chains.definitions.len());
        s.chains.definitions.push(parallel);
    }
    Some(s)
}
