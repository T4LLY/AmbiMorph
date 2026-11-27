//! Catalogue identifiers and explicitly configured experimental parameters.
use crate::filters::FilterKind;
use reverb_core::module::{ModuleParameter, ParameterKind};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Texture(crate::Texture),
    AllPass {
        samples: usize,
        coefficient: f32,
    },
    NestedAllPass {
        outer_samples: usize,
        inner_samples: usize,
        outer: f32,
        inner: f32,
    },
    Dispersion {
        sections: Vec<(usize, f32)>,
    },
    VelvetDiffusion {
        taps: Vec<(usize, f32)>,
    },
    Filter {
        kind: FilterKind,
        hz: f32,
        q: f32,
        db: f32,
    },
    Formant {
        first_hz: f32,
        second_hz: f32,
        q: f32,
    },
    Phaser {
        stages: usize,
        center: f32,
        depth: f32,
        hz: f32,
    },
    DelayModulation {
        base_samples: f32,
        depth_samples: f32,
        hz: f32,
    },
    FrequencyShift {
        half_taps: usize,
        hz: f32,
    },
    RingModulation {
        hz: f32,
    },
    Saturation {
        drive: f32,
    },
    EnvelopeGate {
        threshold: f32,
        release: f32,
    },
    PitchShift {
        block: usize,
        ratio: f32,
    },
    Granular {
        block: usize,
        grain: usize,
        ratio: f32,
    },
    Reverse {
        block: usize,
    },
    SpectralShift {
        block: usize,
        bins: i32,
    },
    SpectralBlur {
        block: usize,
        radius: usize,
    },
    HarmonicResonance {
        block: usize,
        fundamental: f32,
        amount: f32,
    },
}

// Constants use explicit metadata; unapproved musical ranges remain absent.
const fn p(id: &'static str, kind: ParameterKind, unit: &'static str) -> ModuleParameter {
    ModuleParameter {
        id,
        kind,
        unit,
        numeric_range: None,
        modulation_allowed: false,
    }
}
use ParameterKind::{Float as F, Integer as I};
const ALLPASS: &[ModuleParameter] = &[p("samples", I, "samples"), p("coefficient", F, "ratio")];
const NESTED: &[ModuleParameter] = &[
    p("outer_samples", I, "samples"),
    p("inner_samples", I, "samples"),
    p("outer", F, "ratio"),
    p("inner", F, "ratio"),
];
const GAIN_FILTER: &[ModuleParameter] = &[p("hz", F, "Hz"), p("q", F, "ratio"), p("db", F, "dB")];
const FILTER: &[ModuleParameter] = &[p("hz", F, "Hz"), p("q", F, "ratio")];
const FORMANT: &[ModuleParameter] = &[
    p("first_hz", F, "Hz"),
    p("second_hz", F, "Hz"),
    p("q", F, "ratio"),
];
const PHASER: &[ModuleParameter] = &[
    p("stages", I, "count"),
    p("center", F, "ratio"),
    p("depth", F, "ratio"),
    p("hz", F, "Hz"),
];
const MOD_DELAY: &[ModuleParameter] = &[
    p("base_samples", F, "samples"),
    p("depth_samples", F, "samples"),
    p("hz", F, "Hz"),
];
const SHIFT: &[ModuleParameter] = &[p("half_taps", I, "samples"), p("hz", F, "Hz")];
const GATE: &[ModuleParameter] = &[p("threshold", F, "amplitude"), p("release", F, "ratio")];
const PITCH: &[ModuleParameter] = &[p("block", I, "samples"), p("ratio", F, "ratio")];
const GRANULAR: &[ModuleParameter] = &[
    p("block", I, "samples"),
    p("grain", I, "samples"),
    p("ratio", F, "ratio"),
];
const SPECTRAL_SHIFT: &[ModuleParameter] = &[p("block", I, "samples"), p("bins", I, "bins")];
const BLUR: &[ModuleParameter] = &[p("block", I, "samples"), p("radius", I, "bins")];
const HARMONIC: &[ModuleParameter] = &[
    p("block", I, "samples"),
    p("fundamental", F, "Hz"),
    p("amount", F, "ratio"),
];
const HZ: &[ModuleParameter] = &[p("hz", F, "Hz")];
const DRIVE: &[ModuleParameter] = &[p("drive", F, "ratio")];
const BLOCK: &[ModuleParameter] = &[p("block", I, "samples")];

impl Effect {
    pub fn requires_stereo(&self) -> bool {
        matches!(
            self,
            Self::Texture(
                crate::Texture::Spatial { .. }
                    | crate::Texture::Cross { .. }
                    | crate::Texture::DualTank { .. }
            )
        )
    }
    pub fn external_only(&self) -> bool {
        matches!(self, Self::Texture(_)) || crate::HIGH_COST.contains(&self.catalogue_id())
    }
    pub(crate) fn catalogue_id(&self) -> &'static str {
        match self {
            Self::Texture(t) => t.id(),
            Self::AllPass { .. } => "allpass",
            Self::NestedAllPass { .. } => "nested_allpass",
            Self::Dispersion { .. } => "dispersion",
            Self::VelvetDiffusion { .. } => "velvet_diffusion",
            Self::Filter { kind, .. } => match kind {
                FilterKind::LowPass => "lowpass",
                FilterKind::HighPass => "highpass",
                FilterKind::LowShelf => "low_shelf",
                FilterKind::HighShelf => "high_shelf",
                FilterKind::Bell => "bell",
                FilterKind::Notch => "notch",
                FilterKind::Resonator => "resonator",
            },
            Self::Formant { .. } => "formant",
            Self::Phaser { .. } => "phaser",
            Self::DelayModulation { .. } => "delay_modulation",
            Self::FrequencyShift { .. } => "frequency_shift",
            Self::RingModulation { .. } => "ring_modulation",
            Self::Saturation { .. } => "saturation",
            Self::EnvelopeGate { .. } => "envelope_gate",
            Self::PitchShift { .. } => "pitch_shift",
            Self::Granular { .. } => "granular",
            Self::Reverse { .. } => "reverse",
            Self::SpectralShift { .. } => "spectral_shift",
            Self::SpectralBlur { .. } => "spectral_blur",
            Self::HarmonicResonance { .. } => "harmonic_resonance",
        }
    }
    pub(crate) fn catalogue_parameters(&self) -> &'static [ModuleParameter] {
        match self {
            Self::Texture(t) => t.parameters(),
            Self::AllPass { .. } => ALLPASS,
            Self::NestedAllPass { .. } => NESTED,
            Self::Dispersion { .. } | Self::VelvetDiffusion { .. } => &[], // structured tap/section arrays, not scalar automation
            Self::Filter {
                kind: FilterKind::LowShelf | FilterKind::HighShelf | FilterKind::Bell,
                ..
            } => GAIN_FILTER,
            Self::Filter { .. } => FILTER,
            Self::Formant { .. } => FORMANT,
            Self::Phaser { .. } => PHASER,
            Self::DelayModulation { .. } => MOD_DELAY,
            Self::FrequencyShift { .. } => SHIFT,
            Self::RingModulation { .. } => HZ,
            Self::Saturation { .. } => DRIVE,
            Self::EnvelopeGate { .. } => GATE,
            Self::PitchShift { .. } => PITCH,
            Self::Granular { .. } => GRANULAR,
            Self::Reverse { .. } => BLOCK,
            Self::SpectralShift { .. } => SPECTRAL_SHIFT,
            Self::SpectralBlur { .. } => BLUR,
            Self::HarmonicResonance { .. } => HARMONIC,
        }
    }
}
