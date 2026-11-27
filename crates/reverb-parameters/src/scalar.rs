#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Milliseconds,
    Seconds,
    Ratio,
    Percent,
    Hertz,
    Decibels,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarId {
    PreDelay,
    Decay,
    Size,
    MainDelay,
    Attack,
    Diffusion,
    Scatter,
    Bloom,
    Texture,
    Width,
    DecayRatio,
    EqFrequency,
    EqQ,
    ModulationRate,
    ModulationDepth,
    ModulationMasterDepth,
    Mix,
    InputGain,
    OutputGain,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParameterSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub unit: Unit,
    pub min: f32,
    pub max: f32,
    // None means an algorithm-generated or module-dependent default.
    pub default: Option<f32>,
    // None means the automation contract has not yet been approved.
    pub automatable: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueError {
    NonFinite,
    OutOfRange,
    InvalidSampleRate,
}

impl ParameterSpec {
    pub fn validate(self, value: f32, sample_rate: f32) -> Result<f32, ValueError> {
        if !sample_rate.is_finite() || !(44_100.0..=192_000.0).contains(&sample_rate) {
            return Err(ValueError::InvalidSampleRate);
        }
        if !value.is_finite() {
            return Err(ValueError::NonFinite);
        }
        if !(self.min..=self.max).contains(&value)
            || (self.unit == Unit::Hertz && value >= sample_rate * 0.5)
        {
            return Err(ValueError::OutOfRange);
        }
        Ok(value)
    }
}

impl ScalarId {
    pub const fn spec(self) -> ParameterSpec {
        match self {
            Self::PreDelay => ParameterSpec {
                id: "pre_delay",
                name: "Pre-delay",
                unit: Unit::Milliseconds,
                min: 0.0,
                max: 500.0,
                default: Some(0.0),
                automatable: None,
            },
            Self::Decay => ParameterSpec {
                id: "decay",
                name: "Decay",
                unit: Unit::Seconds,
                min: 0.1,
                max: 120.0,
                default: Some(3.0),
                automatable: None,
            },
            Self::Size => ParameterSpec {
                id: "size",
                name: "Size",
                unit: Unit::Ratio,
                min: 0.1,
                max: 10.0,
                default: Some(1.0),
                automatable: None,
            },
            Self::MainDelay => ParameterSpec {
                id: "main_delay",
                name: "Main Delay",
                unit: Unit::Milliseconds,
                min: 1.0,
                max: 1000.0,
                default: None,
                automatable: None,
            },
            Self::Attack => ParameterSpec {
                id: "attack",
                name: "Attack",
                unit: Unit::Milliseconds,
                min: 0.0,
                max: 2000.0,
                default: Some(0.0),
                automatable: None,
            },
            Self::Diffusion => ParameterSpec {
                id: "diffusion",
                name: "Diffusion",
                unit: Unit::Percent,
                min: 0.0,
                max: 100.0,
                default: Some(75.0),
                automatable: None,
            },
            Self::Scatter => ParameterSpec {
                id: "scatter",
                name: "Scatter",
                unit: Unit::Percent,
                min: 0.0,
                max: 100.0,
                default: Some(50.0),
                automatable: None,
            },
            Self::Bloom => ParameterSpec {
                id: "bloom",
                name: "Bloom",
                unit: Unit::Percent,
                min: 0.0,
                max: 100.0,
                default: Some(0.0),
                automatable: None,
            },
            Self::Texture => ParameterSpec {
                id: "texture",
                name: "Texture",
                unit: Unit::Percent,
                min: 0.0,
                max: 100.0,
                default: Some(50.0),
                automatable: None,
            },
            Self::Width => ParameterSpec {
                id: "width",
                name: "Width",
                unit: Unit::Percent,
                min: 0.0,
                max: 200.0,
                default: Some(100.0),
                automatable: None,
            },
            Self::DecayRatio => ParameterSpec {
                id: "decay_ratio",
                name: "Decay Ratio",
                unit: Unit::Ratio,
                min: 0.01,
                max: 10.0,
                default: Some(1.0),
                automatable: None,
            },
            Self::EqFrequency => ParameterSpec {
                id: "eq_frequency",
                name: "EQ Frequency",
                unit: Unit::Hertz,
                min: 20.0,
                max: 20000.0,
                default: None,
                automatable: None,
            },
            Self::EqQ => ParameterSpec {
                id: "eq_q",
                name: "EQ Q",
                unit: Unit::Ratio,
                min: 0.1,
                max: 20.0,
                default: Some(0.707),
                automatable: None,
            },
            Self::ModulationRate => ParameterSpec {
                id: "modulation_rate",
                name: "Modulation Rate",
                unit: Unit::Hertz,
                min: 0.001,
                max: 20.0,
                default: Some(0.2),
                automatable: None,
            },
            Self::ModulationDepth => ParameterSpec {
                id: "modulation_depth",
                name: "Modulation Depth",
                unit: Unit::Milliseconds,
                min: 0.0,
                max: 20.0,
                default: Some(0.0),
                automatable: None,
            },
            Self::ModulationMasterDepth => ParameterSpec {
                id: "modulation_master_depth",
                name: "Modulation Master Depth",
                unit: Unit::Percent,
                min: 0.0,
                max: 100.0,
                default: Some(100.0),
                automatable: Some(true),
            },
            Self::Mix => ParameterSpec {
                id: "mix",
                name: "Dry/Wet",
                unit: Unit::Percent,
                min: 0.0,
                max: 100.0,
                default: Some(30.0),
                automatable: None,
            },
            Self::InputGain => ParameterSpec {
                id: "input_gain",
                name: "Input Gain",
                unit: Unit::Decibels,
                min: -60.0,
                max: 12.0,
                default: Some(0.0),
                automatable: None,
            },
            Self::OutputGain => ParameterSpec {
                id: "output_gain",
                name: "Output Gain",
                unit: Unit::Decibels,
                min: -60.0,
                max: 12.0,
                default: Some(0.0),
                automatable: Some(true),
            },
        }
    }
}

pub const SCALARS: &[ScalarId] = &[
    ScalarId::PreDelay,
    ScalarId::Decay,
    ScalarId::Size,
    ScalarId::MainDelay,
    ScalarId::Attack,
    ScalarId::Diffusion,
    ScalarId::Scatter,
    ScalarId::Bloom,
    ScalarId::Texture,
    ScalarId::Width,
    ScalarId::DecayRatio,
    ScalarId::EqFrequency,
    ScalarId::EqQ,
    ScalarId::ModulationRate,
    ScalarId::ModulationDepth,
    ScalarId::ModulationMasterDepth,
    ScalarId::Mix,
    ScalarId::InputGain,
    ScalarId::OutputGain,
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_defaults_valid() {
        let mut ids = HashSet::new();
        for id in SCALARS {
            let spec = id.spec();
            assert!(ids.insert(spec.id));
            if let Some(value) = spec.default {
                assert_eq!(spec.validate(value, 44_100.0), Ok(value));
            }
        }
    }

    #[test]
    fn rejects_invalid_values() {
        let spec = ScalarId::OutputGain.spec();
        assert_eq!(
            spec.validate(f32::NAN, 48_000.0),
            Err(ValueError::NonFinite)
        );
        assert_eq!(spec.validate(13.0, 48_000.0), Err(ValueError::OutOfRange));
        assert_eq!(spec.validate(0.0, 0.0), Err(ValueError::InvalidSampleRate));
    }
}
