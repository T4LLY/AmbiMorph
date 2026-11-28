//! Feed-forward texture processors. Feedback certification is deliberately separate.
mod diffusion;
mod grains;
mod special;
mod spectral;
mod stereo;
mod tank;
mod temporal;
pub use stereo::{StereoEffect, StereoParameter};

use reverb_core::audio::PrepareSpec;
use reverb_core::module::{
    FreezeCompatibility, GainEvidence, ModuleParameter, ParameterKind, PrepareError, PreparedInfo,
    PreparedModule,
};

pub const TEXTURE_IDS: &[&str] = &[
    "cloud_diffuser",
    "bloom",
    "organic_modulation",
    "dark_velvet",
    "multi_tap_smear",
    "multiband_diffusion",
    "granular_cloud",
    "spectral_mist",
    "harmonic_halo",
    "reverse_cloud",
    "soft_body",
    "transient_softener",
    "temporal_stretch",
    "spatial_drift",
    "cross_diffusion",
    "dual_tank",
    "slow_frequency_drift",
    "spectral_resonance",
    "dynamic_swell",
    "infinite_texture",
];

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Texture {
    Cloud {
        smear_ms: f32,
        stages: usize,
        diffusion: f32,
    },
    Bloom {
        rise_ms: f32,
        density: usize,
    },
    Organic {
        depth_ms: f32,
        rate_hz: f32,
        voices: usize,
    },
    DarkVelvet {
        smear_ms: f32,
        density: usize,
        color_hz: f32,
    },
    MultiTap {
        smear_ms: f32,
        density: usize,
    },
    Multiband {
        smear_ms: f32,
        crossover_hz: f32,
        high_ratio: f32,
    },
    Granular {
        grain_ms: f32,
        jitter_ms: f32,
        cents: f32,
        voices: usize,
    },
    Spectral {
        block: usize,
        radius: usize,
        persistence: f32,
    },
    Halo {
        grain_ms: f32,
        cents: f32,
        voices: usize,
    },
    Reverse {
        grain_ms: f32,
        jitter_ms: f32,
        voices: usize,
    },
    Body {
        drive: f32,
        color_hz: f32,
    },
    Softener {
        attack_ms: f32,
        amount: f32,
    },
    Stretch {
        grain_ms: f32,
        factor: f32,
        voices: usize,
    },
    SlowDrift {
        depth_hz: f32,
        rate_hz: f32,
    },
    Resonance {
        fundamental_hz: f32,
        decay_s: f32,
        amount: f32,
        harmonics: usize,
    },
    Swell {
        rise_ms: f32,
        release_ms: f32,
        amount: f32,
    },
    Infinite {
        size_ms: f32,
        sustain: f32,
        injection: f32,
    },
    Spatial {
        rate_hz: f32,
        depth: f32,
    },
    Cross {
        smear_ms: f32,
        diffusion: f32,
        coupling: f32,
    },
    DualTank {
        short_s: f32,
        long_s: f32,
        size: f32,
        balance: f32,
    },
}

const fn p(id: &'static str, kind: ParameterKind, unit: &'static str) -> ModuleParameter {
    ModuleParameter {
        id,
        kind,
        unit,
        numeric_range: None,
        modulation_allowed: false,
    }
}
const fn modulated(id: &'static str, unit: &'static str, min: f64, max: f64) -> ModuleParameter {
    ModuleParameter {
        id,
        kind: ParameterKind::Float,
        unit,
        numeric_range: Some((min, max)),
        modulation_allowed: true,
    }
}
use ParameterKind::{Float as F, Integer as I};
const SMEAR: ModuleParameter = p("smear_ms", F, "ms");
const DENSITY: ModuleParameter = p("density", I, "count");
const GRAIN: ModuleParameter = p("grain_ms", F, "ms");
const JITTER: ModuleParameter = p("jitter_ms", F, "ms");
const CENTS: ModuleParameter = p("cents", F, "cents");
const VOICES: ModuleParameter = p("voices", I, "count");
const COLOR: ModuleParameter = p("color_hz", F, "Hz");

const CLOUD_PARAMS: &[ModuleParameter] =
    &[SMEAR, p("stages", I, "count"), p("diffusion", F, "ratio")];
const BLOOM_PARAMS: &[ModuleParameter] = &[p("rise_ms", F, "ms"), DENSITY];
const ORGANIC_PARAMS: &[ModuleParameter] = &[p("depth_ms", F, "ms"), p("rate_hz", F, "Hz"), VOICES];
const DARKVELVET_PARAMS: &[ModuleParameter] = &[SMEAR, DENSITY, COLOR];
const MULTITAP_PARAMS: &[ModuleParameter] = &[SMEAR, DENSITY];
const MULTIBAND_PARAMS: &[ModuleParameter] = &[
    SMEAR,
    p("crossover_hz", F, "Hz"),
    p("high_ratio", F, "ratio"),
];
const GRANULAR_PARAMS: &[ModuleParameter] = &[GRAIN, JITTER, CENTS, VOICES];
const SPECTRAL_PARAMS: &[ModuleParameter] = &[
    p("block", I, "samples"),
    p("radius", I, "bins"),
    p("persistence", F, "ratio"),
];
const HALO_PARAMS: &[ModuleParameter] = &[GRAIN, CENTS, VOICES];
const REVERSE_PARAMS: &[ModuleParameter] = &[GRAIN, JITTER, VOICES];
const BODY_PARAMS: &[ModuleParameter] = &[p("drive", F, "ratio"), COLOR];
const SOFTENER_PARAMS: &[ModuleParameter] = &[p("attack_ms", F, "ms"), p("amount", F, "ratio")];

const STRETCH_PARAMS: &[ModuleParameter] = &[GRAIN, p("factor", F, "ratio"), VOICES];
const DRIFT_PARAMS: &[ModuleParameter] = &[p("depth_hz", F, "Hz"), p("rate_hz", F, "Hz")];
const RESONANCE_PARAMS: &[ModuleParameter] = &[
    p("fundamental_hz", F, "Hz"),
    p("decay_s", F, "s"),
    p("amount", F, "ratio"),
    p("harmonics", I, "count"),
];
const SWELL_PARAMS: &[ModuleParameter] = &[
    p("rise_ms", F, "ms"),
    p("release_ms", F, "ms"),
    p("amount", F, "ratio"),
];
const INFINITE_PARAMS: &[ModuleParameter] = &[
    p("size_ms", F, "ms"),
    p("sustain", F, "ratio"),
    p("injection", F, "ratio"),
];
const SPATIAL_PARAMS: &[ModuleParameter] = &[
    modulated("rate_hz", "Hz", 0.02, 3.0),
    modulated("depth", "ratio", 0.0, 1.0),
];
const CROSS_PARAMS: &[ModuleParameter] = &[
    SMEAR,
    p("diffusion", F, "ratio"),
    modulated("coupling", "ratio", 0.0, 1.0),
];
const TANK_PARAMS: &[ModuleParameter] = &[
    p("short_s", F, "s"),
    p("long_s", F, "s"),
    p("size", F, "ratio"),
    modulated("balance", "ratio", 0.0, 1.0),
];

impl Texture {
    pub(crate) fn id(&self) -> &'static str {
        match self {
            Self::Cloud { .. } => "cloud_diffuser",
            Self::Bloom { .. } => "bloom",
            Self::Organic { .. } => "organic_modulation",
            Self::DarkVelvet { .. } => "dark_velvet",
            Self::MultiTap { .. } => "multi_tap_smear",
            Self::Multiband { .. } => "multiband_diffusion",
            Self::Granular { .. } => "granular_cloud",
            Self::Spectral { .. } => "spectral_mist",
            Self::Halo { .. } => "harmonic_halo",
            Self::Reverse { .. } => "reverse_cloud",
            Self::Body { .. } => "soft_body",
            Self::Softener { .. } => "transient_softener",
            Self::Stretch { .. } => "temporal_stretch",
            Self::SlowDrift { .. } => "slow_frequency_drift",
            Self::Resonance { .. } => "spectral_resonance",
            Self::Swell { .. } => "dynamic_swell",
            Self::Infinite { .. } => "infinite_texture",
            Self::Spatial { .. } => "spatial_drift",
            Self::Cross { .. } => "cross_diffusion",
            Self::DualTank { .. } => "dual_tank",
        }
    }
    pub(crate) fn parameters(&self) -> &'static [ModuleParameter] {
        match self {
            Self::Cloud { .. } => CLOUD_PARAMS,
            Self::Bloom { .. } => BLOOM_PARAMS,
            Self::Organic { .. } => ORGANIC_PARAMS,
            Self::DarkVelvet { .. } => DARKVELVET_PARAMS,
            Self::MultiTap { .. } => MULTITAP_PARAMS,
            Self::Multiband { .. } => MULTIBAND_PARAMS,
            Self::Granular { .. } => GRANULAR_PARAMS,
            Self::Spectral { .. } => SPECTRAL_PARAMS,
            Self::Halo { .. } => HALO_PARAMS,
            Self::Reverse { .. } => REVERSE_PARAMS,
            Self::Body { .. } => BODY_PARAMS,
            Self::Softener { .. } => SOFTENER_PARAMS,
            Self::Stretch { .. } => STRETCH_PARAMS,
            Self::SlowDrift { .. } => DRIFT_PARAMS,
            Self::Resonance { .. } => RESONANCE_PARAMS,
            Self::Swell { .. } => SWELL_PARAMS,
            Self::Infinite { .. } => INFINITE_PARAMS,
            Self::Spatial { .. } => SPATIAL_PARAMS,
            Self::Cross { .. } => CROSS_PARAMS,
            Self::DualTank { .. } => TANK_PARAMS,
        }
    }
    pub(crate) fn prepare(
        &self,
        spec: PrepareSpec,
    ) -> Result<Box<dyn PreparedModule>, PrepareError> {
        self.prepare_channel(spec, 0)
    }

    pub(super) fn prepare_channel(
        &self,
        spec: PrepareSpec,
        channel: u32,
    ) -> Result<Box<dyn PreparedModule>, PrepareError> {
        match *self {
            Self::Granular {
                grain_ms,
                jitter_ms,
                cents,
                voices,
            } => grains::prepare(spec, grain_ms, jitter_ms, cents, voices, false, channel),
            Self::Halo {
                grain_ms,
                cents,
                voices,
            } => grains::prepare(spec, grain_ms, 0.0, cents, voices, false, channel),
            Self::Reverse {
                grain_ms,
                jitter_ms,
                voices,
            } => grains::prepare(spec, grain_ms, jitter_ms, 0.0, voices, true, channel),
            Self::Spectral {
                block,
                radius,
                persistence,
            } => spectral::prepare(block, radius, persistence, channel),
            Self::Stretch {
                grain_ms,
                factor,
                voices,
            } => temporal::prepare(spec, grain_ms, factor, voices),
            Self::SlowDrift { depth_hz, rate_hz } => special::drift(spec, depth_hz, rate_hz),
            Self::Resonance {
                fundamental_hz,
                decay_s,
                amount,
                harmonics,
            } => special::resonance(spec, fundamental_hz, decay_s, amount, harmonics),
            Self::Swell {
                rise_ms,
                release_ms,
                amount,
            } => special::swell(spec, rise_ms, release_ms, amount),
            Self::Infinite {
                size_ms,
                sustain,
                injection,
            } => special::infinite(spec, size_ms, sustain, injection),
            Self::Spatial { .. } | Self::Cross { .. } | Self::DualTank { .. } => {
                Err(PrepareError::UnsupportedConfiguration)
            }
            _ => diffusion::prepare(self, spec, channel),
        }
    }
}

fn info(bytes: usize, delay: usize) -> PreparedInfo {
    PreparedInfo {
        memory_bytes: bytes,
        internal_delay_samples: delay,
        additional_path_delay_samples: delay,
        gain_evidence: GainEvidence::Unverified,
        freeze: FreezeCompatibility::Unsupported,
        can_migrate_state: false,
    }
}

fn range(x: f32, min: f32, max: f32) -> Result<f32, PrepareError> {
    if (min..=max).contains(&x) {
        Ok(x)
    } else {
        Err(PrepareError::InvalidParameter)
    }
}
fn count(x: usize, min: usize, max: usize) -> Result<usize, PrepareError> {
    if (min..=max).contains(&x) {
        Ok(x)
    } else {
        Err(PrepareError::InvalidParameter)
    }
}
fn samples(ms: f32, rate: f32) -> usize {
    (ms * rate / 1000.0).round().max(1.0) as usize
}
// Feed-forward-only trial gain: approach equal-power summation for spread
// voices, retain unity for coincident reads, and cap coherent gain at 2x.
// This is a statistical correction, not a bound on arbitrary input energy.
fn overlap_gain(effective_voices: f32, spread_ms: f32) -> f32 {
    let blend = spread_ms.clamp(0.0, 1.0);
    1.0 + blend * (effective_voices.sqrt().clamp(1.0, 2.0) - 1.0)
}

fn finite(x: f32) -> f32 {
    if x.is_finite() && !x.is_subnormal() {
        x
    } else {
        0.0
    }
}
