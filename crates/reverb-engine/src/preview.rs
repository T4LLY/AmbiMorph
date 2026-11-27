//! Phase 2 audition/measurement fixture. These choices are NOT the final
//! product defaults; the existing approval gate remains in force.
use reverb_core::audio::PrepareSpec;
use reverb_core::decay::DecayCurve;
use reverb_core::delay::{DelayPlan, Distribution, MAX_LINES};
use reverb_core::diffusion::DiffusionConfig;
use reverb_core::network::{NetworkConfig, NetworkError};
use reverb_core::reflections::ReflectionConfig;
use reverb_core::spatial::SpatialConfig;
use reverb_core::temporal::{InputDiffusionConfig, TemporalConfig};
use reverb_core::wet::{WetConfig, WetError};
use reverb_parameters::{DelayLines, DiffusionEngine};

pub fn preview_config(
    spec: PrepareSpec,
    lines: DelayLines,
    engine: DiffusionEngine,
) -> Result<WetConfig, WetError> {
    let rate = spec.sample_rate();
    let mut plan = DelayPlan {
        seed: 42,
        size: 1.0,
        center_ms: 37.0,
        spread: 0.85,
        regularity: 0.35,
        distribution: Distribution::Logarithmic,
        manual_ms: [None; MAX_LINES],
        locked: [false; MAX_LINES],
    };
    let lengths = plan
        .regenerate(rate, lines)
        .map_err(|_| WetError::Network(NetworkError::Delay))?;
    let short = std::array::from_fn(|i| ((1.1 + i as f32 * 0.37) * rate / 1000.0).round() as usize);
    let diffusion = match engine {
        DiffusionEngine::Matrix => DiffusionConfig::Matrix,
        DiffusionEngine::AllPass => DiffusionConfig::AllPass {
            coefficient: 0.65,
            delay_samples: short,
        },
        DiffusionEngine::Scattering => DiffusionConfig::Scattering {
            seed: 42,
            stage_delays: vec![short, std::array::from_fn(|i| short[MAX_LINES - 1 - i] / 2)],
        },
    };
    Ok(WetConfig {
        network: NetworkConfig {
            lengths,
            diffusion,
            decay: DecayCurve::flat(3.0),
            spatial: SpatialConfig::seeded(42, 1.0),
        },
        secondary: None,
        reflections: ReflectionConfig::Off,
        temporal: TemporalConfig::default(),
        input_diffusion: InputDiffusionConfig::default(),
        pre_delay_ms: 0.0,
        early_gain: 1.0,
        late_gain: 1.0,
        input_gain_db: 0.0,
        input_eq: Vec::new(),
        output_eq: Vec::new(),
    })
}
