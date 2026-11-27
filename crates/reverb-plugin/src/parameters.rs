use nice_plug::params::persist::PersistentField;
use nice_plug::prelude::*;
use reverb_parameters::ScalarId;
use reverb_presets::Settings;
use std::sync::Mutex;

#[derive(Default)]
pub struct GraphState {
    settings: Mutex<Settings>,
    last_good: Mutex<Settings>,
    message: Mutex<String>,
}
impl GraphState {
    pub fn clear_session_hybrid(&self) {
        for state in [&self.settings, &self.last_good] {
            let mut state = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.hybrid.as_ref().is_some_and(|c| !c.embed_in_state) {
                state.hybrid = None;
            }
        }
    }
    pub fn snapshot(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    pub fn replace(&self, next: Settings) {
        *self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = next;
    }
    pub fn compare_replace(&self, current: &Settings, next: Settings) -> bool {
        let mut settings = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if &*settings != current {
            return false;
        }
        *settings = next;
        true
    }
    pub fn last_good(&self) -> Settings {
        self.last_good
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    pub fn accept(&self, settings: &Settings) {
        *self
            .last_good
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = settings.clone();
    }
    pub fn message(&self) -> String {
        self.message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    pub fn set_message(&self, message: String) {
        *self
            .message
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = message;
    }
    pub fn reject_if_current(&self, rejected: &Settings, accepted: &Settings, error: String) {
        let mut current = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if &*current == rejected {
            *current = accepted.clone();
            self.set_message(error);
        }
    }
}
impl PersistentField<'_, Settings> for GraphState {
    fn set(&self, new_value: Settings) {
        self.replace(new_value);
    }
    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&Settings) -> R,
    {
        f(&self.snapshot())
    }
}

#[derive(Params)]
pub struct HostParameters {
    #[id = "output_gain"]
    pub output_gain: FloatParam,
    #[id = "modulation_master_depth"]
    pub modulation_depth: FloatParam,
    #[id = "bypass"]
    pub bypass: BoolParam,
    #[persist = "graph-settings"]
    pub graph: GraphState,
}

impl Default for HostParameters {
    fn default() -> Self {
        let spec = ScalarId::OutputGain.spec();
        let modulation = ScalarId::ModulationMasterDepth.spec();
        Self {
            modulation_depth: FloatParam::new(
                modulation.name,
                modulation.default.expect("master depth default"),
                FloatRange::Linear {
                    min: modulation.min,
                    max: modulation.max,
                },
            )
            .with_unit(" %"),
            bypass: BoolParam::new("Bypass", false).make_bypass(),
            graph: GraphState::default(),
            output_gain: FloatParam::new(
                spec.name,
                spec.default.expect("output gain has an approved default"),
                FloatRange::Linear {
                    min: spec.min,
                    max: spec.max,
                },
            )
            .with_unit(" dB"),
        }
    }
}
