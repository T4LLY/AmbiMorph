use crate::{NetworkSettings, Settings};
use reverb_core::audio::PrepareSpec;
use reverb_core::decay::DecayCurve;
use reverb_core::spatial::SpatialConfig;
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_engine::modulation::ModulationConfig;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Full,
    Network,
    Chain,
    Module,
    Decay,
    Spatial,
    Hybrid,
    Modulation,
    Ir,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Payload {
    Full(Box<Settings>),
    Network(Box<NetworkSettings>),
    FxChain(ChainDefinition),
    Module(EffectSlot),
    Decay(DecayCurve),
    Spatial(Box<SpatialConfig>),
    Hybrid(Option<std::sync::Arc<reverb_hybrid::preview::PreviewConfig>>),
    Modulation(ModulationConfig),
    Ir(Box<[Option<reverb_hybrid::preview::PreviewSlot>; 2]>),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    schema_version: u32,
    payload: Payload,
}

impl Preset {
    pub fn capture(
        settings: &Settings,
        scope: Scope,
        chain: usize,
        module: usize,
    ) -> Result<Self, String> {
        let payload = match scope {
            Scope::Full => {
                let mut saved = settings.clone();
                if saved.hybrid.as_ref().is_some_and(|c| !c.embed_in_state) {
                    saved.hybrid = None;
                }
                Payload::Full(Box::new(saved))
            }
            Scope::Network => Payload::Network(Box::new(settings.network.clone())),
            Scope::Chain => Payload::FxChain(
                settings
                    .chains
                    .definitions
                    .get(chain)
                    .ok_or("No selected chain")?
                    .clone(),
            ),
            Scope::Module => Payload::Module(
                settings
                    .chains
                    .definitions
                    .get(chain)
                    .and_then(|c| c.modules.get(module))
                    .ok_or("No selected module")?
                    .clone(),
            ),
            Scope::Decay => Payload::Decay(settings.decay.clone()),
            Scope::Spatial => Payload::Spatial(Box::new(settings.spatial.clone())),
            Scope::Modulation => Payload::Modulation(settings.modulation.clone()),
            Scope::Ir => {
                let config = settings.hybrid.as_ref().ok_or("No applied hybrid IR")?;
                if !config.embed_in_state {
                    return Err("Enable IR embedding before saving an IR preset".into());
                }
                Payload::Ir(Box::new(config.slots.clone()))
            }
            Scope::Hybrid => {
                if settings.hybrid.as_ref().is_some_and(|c| !c.embed_in_state) {
                    return Err(
                        "Enable IR embedding in Hybrid before saving a Hybrid preset".into(),
                    );
                }
                Payload::Hybrid(settings.hybrid.clone())
            }
        };
        Ok(Self {
            schema_version: 2,
            payload,
        })
    }
    /// Scope of the stored payload; used to show partial-load targets.
    pub fn scope(&self) -> Scope {
        match self.payload {
            Payload::Full(_) => Scope::Full,
            Payload::Network(_) => Scope::Network,
            Payload::FxChain(_) => Scope::Chain,
            Payload::Module(_) => Scope::Module,
            Payload::Decay(_) => Scope::Decay,
            Payload::Spatial(_) => Scope::Spatial,
            Payload::Hybrid(_) => Scope::Hybrid,
            Payload::Modulation(_) => Scope::Modulation,
            Payload::Ir(_) => Scope::Ir,
        }
    }
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn from_json(json: &str) -> Result<Self, String> {
        let preset: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if preset.schema_version != 2 {
            return Err(
                "Unsupported preset schema; v1 gain-only presets require explicit migration".into(),
            );
        }
        Ok(preset)
    }
    /// Transactional partial load. Caller commits only the returned settings.
    pub fn apply(
        &self,
        current: &Settings,
        chain: usize,
        module: usize,
        spec: PrepareSpec,
    ) -> Result<Settings, String> {
        let mut next = current.clone();
        match &self.payload {
            Payload::Full(v) => next = v.as_ref().clone(),
            Payload::Network(v) => next.network = v.as_ref().clone(),
            Payload::FxChain(v) => {
                *next
                    .chains
                    .definitions
                    .get_mut(chain)
                    .ok_or("No selected chain")? = v.clone()
            }
            Payload::Module(v) => {
                *next
                    .chains
                    .definitions
                    .get_mut(chain)
                    .and_then(|c| c.modules.get_mut(module))
                    .ok_or("No selected module")? = v.clone()
            }
            Payload::Decay(v) => next.decay = v.clone(),
            Payload::Spatial(v) => next.spatial = v.as_ref().clone(),
            Payload::Hybrid(v) => next.hybrid = v.clone(),
            Payload::Modulation(v) => next.modulation = v.clone(),
            Payload::Ir(slots) => {
                let config = next
                    .hybrid
                    .as_mut()
                    .ok_or("Apply a Hybrid route before loading an IR preset")?;
                std::sync::Arc::make_mut(config).slots = slots.as_ref().clone();
            }
        }
        drop(next.prepare(spec)?);
        Ok(next)
    }
}

/// Editor-local history. Audio processing never touches it.
#[derive(Default)]
pub struct History {
    undo: Vec<Settings>,
    redo: Vec<Settings>,
    b: Option<Settings>,
}
impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    /// True once a comparison slot has been stored by `swap_ab`.
    pub fn has_b(&self) -> bool {
        self.b.is_some()
    }
    pub fn record(&mut self, previous: Settings) {
        self.undo.push(previous);
        self.redo.clear();
    }
    pub fn undo(
        &mut self,
        current: &Settings,
        spec: PrepareSpec,
    ) -> Result<Option<Settings>, String> {
        if let Some(previous) = self.undo.last() {
            drop(previous.prepare(spec)?);
        }
        let Some(previous) = self.undo.pop() else {
            return Ok(None);
        };
        self.redo.push(current.clone());
        Ok(Some(previous))
    }
    pub fn redo(
        &mut self,
        current: &Settings,
        spec: PrepareSpec,
    ) -> Result<Option<Settings>, String> {
        if let Some(next) = self.redo.last() {
            drop(next.prepare(spec)?);
        }
        let Some(next) = self.redo.pop() else {
            return Ok(None);
        };
        self.undo.push(current.clone());
        Ok(Some(next))
    }
    pub fn swap_ab(
        &mut self,
        current: &Settings,
        spec: PrepareSpec,
    ) -> Result<Option<Settings>, String> {
        if let Some(other) = &self.b {
            drop(other.prepare(spec)?);
        }
        Ok(self.b.replace(current.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;
    #[test]
    fn partial_roundtrip_preserves_other_fields() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let initial = Settings::default();
        let mut source = initial.clone();
        source.decay.seconds = 6.0;
        source.mix = 91.0;
        let p = Preset::capture(&source, Scope::Decay, 0, 0).unwrap();
        let loaded = Preset::from_json(&p.to_json().unwrap())
            .unwrap()
            .apply(&initial, 0, 0, spec)
            .unwrap();
        assert_eq!(loaded.decay, source.decay);
        assert_eq!(loaded.mix, initial.mix);
        assert_eq!(loaded.network, initial.network);
        assert_eq!(p.scope(), Scope::Decay);
    }
    #[test]
    fn history_reports_available_steps() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let mut history = History::default();
        assert!(!history.can_undo() && !history.can_redo() && !history.has_b());
        let a = Settings::default();
        let mut b = a.clone();
        b.mix = 50.0;
        history.record(a.clone());
        assert!(history.can_undo());
        assert_eq!(history.undo(&b, spec).unwrap(), Some(a.clone()));
        assert!(history.can_redo() && !history.can_undo());
        assert_eq!(history.swap_ab(&a, spec).unwrap(), None);
        assert!(history.has_b());
    }
    #[test]
    fn invalid_preset_does_not_replace_settings() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let initial = Settings::default();
        let mut invalid = initial.clone();
        invalid.decay.seconds = -1.0;
        let p = Preset::capture(&invalid, Scope::Full, 0, 0).unwrap();
        assert!(p.apply(&initial, 0, 0, spec).is_err());
        assert!(
            Preset::from_json(
                &p.to_json()
                    .unwrap()
                    .replace("\"schema_version\": 2", "\"schema_version\": 99")
            )
            .is_err()
        );
    }
}
