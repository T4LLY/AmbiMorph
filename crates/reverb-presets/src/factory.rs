use crate::Settings;
use reverb_core::decay::{DecayPoint, Shape};
use reverb_parameters::DiffusionEngine;

pub const AUDITION_NAMES: [&str; 22] = [
    "Smooth Space",
    "Ethnic Warm",
    "Wooden Temple",
    "Sacred Cave",
    "Breath Space",
    "Percussion Air",
    "Organic Bloom",
    "Floating Mist",
    "Liquid Space",
    "Harmonic Field",
    "Infinite Cloud",
    "Spectral Drift",
    "Dark Chamber",
    "Crystal Air",
    "Abstract Space",
    "Soft Cloud",
    "Organic Fog",
    "Deep Bloom",
    "Liquid Space (Texture)",
    "Lingering Mist",
    "Velvet Abyss",
    "Dream Halo",
];

/// Trial sound-design proposals only. These are not factory-quality presets.
pub fn audition(index: usize) -> Option<Settings> {
    if index >= 15 {
        return crate::texture_candidates::audition(index - 15);
    }
    let (decay, mix, size, engine, high_ratio) = *[
        (3.0, 30.0, 1.0, DiffusionEngine::AllPass, 0.8),
        (2.5, 25.0, 0.8, DiffusionEngine::Matrix, 0.5),
        (4.0, 35.0, 1.4, DiffusionEngine::AllPass, 0.6),
        (8.0, 40.0, 2.0, DiffusionEngine::Scattering, 0.6),
        (2.0, 25.0, 0.7, DiffusionEngine::AllPass, 1.0),
        (1.1, 20.0, 0.6, DiffusionEngine::Matrix, 0.8),
        (5.5, 40.0, 1.2, DiffusionEngine::Scattering, 0.7),
        (12.0, 55.0, 1.8, DiffusionEngine::AllPass, 0.75),
        (7.0, 45.0, 1.0, DiffusionEngine::Scattering, 0.9),
        (6.0, 40.0, 1.1, DiffusionEngine::Matrix, 1.0),
        (60.0, 60.0, 2.0, DiffusionEngine::AllPass, 0.8),
        (14.0, 50.0, 1.5, DiffusionEngine::Scattering, 0.4),
        (4.5, 35.0, 1.3, DiffusionEngine::Matrix, 0.25),
        (3.8, 35.0, 1.2, DiffusionEngine::AllPass, 1.2),
        (18.0, 65.0, 2.5, DiffusionEngine::Scattering, 0.9),
    ]
    .get(index)?;
    let mut s = Settings::default();
    s.decay.seconds = decay;
    s.mix = mix;
    s.network.delays.size = size;
    s.network.engine = engine;
    s.decay.points.push(DecayPoint {
        shape: Shape::HighShelf,
        frequency: 4000.0,
        ratio: high_ratio,
        q: 0.707,
        bypass: false,
    });
    Some(s)
}
