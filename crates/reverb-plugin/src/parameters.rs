use nice_plug::params::persist::PersistentField;
use nice_plug::prelude::*;
use reverb_parameters::ScalarId;
use reverb_presets::Settings;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

pub struct GraphState {
    settings: Mutex<Settings>,
    last_good: Mutex<Settings>,
    message: Mutex<String>,
    revision: AtomicU64,
    // High 32 bits: publication counter; low 32 bits: validated Mix value.
    // A single CAS prevents a prepared graph from overwriting newer Mix edits.
    live_mix: AtomicU64,
}

impl Default for GraphState {
    fn default() -> Self {
        let settings = Settings::default();
        Self {
            live_mix: AtomicU64::new(u64::from(settings.mix.to_bits())),
            last_good: Mutex::new(settings.clone()),
            settings: Mutex::new(settings),
            message: Mutex::default(),
            revision: AtomicU64::new(0),
        }
    }
}

fn next_mix_token(token: u64, mix: f32) -> u64 {
    ((token >> 32).wrapping_add(1) << 32) | u64::from(mix.to_bits())
}
impl GraphState {
    pub fn clear_session_hybrid(&self) {
        for (requested, state) in [(true, &self.settings), (false, &self.last_good)] {
            let mut state = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.hybrid.as_ref().is_some_and(|c| !c.embed_in_state) {
                state.hybrid = None;
                if requested {
                    self.revision.fetch_add(1, Ordering::Release);
                }
            }
        }
    }
    pub fn snapshot(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    pub fn snapshot_versioned(&self) -> (Settings, u64, u64) {
        let settings = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (settings.clone(), self.revision(), self.mix_token())
    }
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
    fn mix_token(&self) -> u64 {
        self.live_mix.load(Ordering::Acquire)
    }
    pub fn mix(&self) -> f32 {
        f32::from_bits(self.mix_token() as u32)
    }
    /// One bounded CAS, including on the audio thread. A concurrent scalar
    /// publication wins over the Mix captured during graph preparation.
    pub fn commit_prepared_mix(&self, token: u64, mix: f32) {
        let _ = self.live_mix.compare_exchange(
            token,
            next_mix_token(token, mix),
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
    pub fn commit_mix_if_current(&self, revision: u64, token: u64, mix: f32) {
        let _settings = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.revision() == revision {
            self.commit_prepared_mix(token, mix);
        }
    }
    fn write_locked(&self, current: &mut Settings, next: Settings) -> bool {
        // Mix has a rate-independent range; use a supported validation rate.
        if ScalarId::Mix.spec().validate(next.mix, 48_000.0).is_err() {
            self.set_message("Invalid Mix; previous settings retained.".into());
            return false;
        }
        if current.same_graph(&next) {
            if current.mix != next.mix {
                let mix = next.mix;
                let publish = |token| Some(next_mix_token(token, mix));
                let _ = self
                    .live_mix
                    .fetch_update(Ordering::AcqRel, Ordering::Acquire, publish);
            }
            *current = next;
        } else {
            *current = next;
            self.revision.fetch_add(1, Ordering::Release);
        }
        true
    }
    pub fn replace(&self, next: Settings) {
        let mut current = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.write_locked(&mut current, next);
    }
    pub fn compare_replace(&self, current: &Settings, next: Settings) -> bool {
        let mut settings = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if &*settings != current {
            return false;
        }
        self.write_locked(&mut settings, next)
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
    pub fn reject_if_current(&self, revision: u64, accepted: &Settings, error: String) {
        let mut current = self
            .settings
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.revision() == revision {
            *current = accepted.clone();
            // A newer independent Mix edit survives a graph rejection.
            current.mix = self.mix();
            self.revision.fetch_add(1, Ordering::Release);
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
