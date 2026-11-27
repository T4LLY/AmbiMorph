//! Versioned product settings and legacy foundation gain format.
mod factory;
mod scoped;
mod settings;
mod texture_candidates;
pub use factory::{AUDITION_NAMES, audition};
pub use scoped::{History, Preset, Scope};
pub use settings::{DualTankSettings, NetworkSettings, Reflections, Settings};

use reverb_parameters::ScalarId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FoundationPreset {
    schema_version: u32,
    pub output_gain_db: f32,
}

#[derive(Debug)]
pub enum PresetError {
    Json(serde_json::Error),
    InvalidValue,
    UnsupportedSchema,
}

impl FoundationPreset {
    pub fn new(output_gain_db: f32) -> Result<Self, PresetError> {
        let preset = Self {
            schema_version: 1,
            output_gain_db,
        };
        preset.validate()?;
        Ok(preset)
    }

    pub fn from_json(json: &str) -> Result<Self, PresetError> {
        let preset: Self = serde_json::from_str(json).map_err(PresetError::Json)?;
        preset.validate()?;
        Ok(preset)
    }

    pub fn to_json(self) -> Result<String, PresetError> {
        self.validate()?;
        serde_json::to_string(&self).map_err(PresetError::Json)
    }

    fn validate(self) -> Result<(), PresetError> {
        if self.schema_version != 1 {
            return Err(PresetError::UnsupportedSchema);
        }
        ScalarId::OutputGain
            .spec()
            .validate(self.output_gain_db, 48_000.0)
            .map_err(|_| PresetError::InvalidValue)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_validation() {
        let preset = FoundationPreset::new(-6.0).unwrap();
        assert_eq!(
            FoundationPreset::from_json(&preset.to_json().unwrap()).unwrap(),
            preset
        );
        assert!(FoundationPreset::new(13.0).is_err());
        assert!(matches!(
            FoundationPreset::from_json(r#"{"schema_version":2,"output_gain_db":0}"#),
            Err(PresetError::UnsupportedSchema)
        ));
        assert!(
            FoundationPreset::from_json(
                r#"{"schema_version":1,"output_gain_db":0,"unknown":true}"#
            )
            .is_err()
        );
    }
}
