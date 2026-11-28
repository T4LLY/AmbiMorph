use crate::handoff::AudioHandoff;
use crate::transition::{PreparedWet, WetTransition};
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::freeze::{FreezeError, FreezeSettings};
use reverb_core::network::Network;
use reverb_core::wet::{WetConfig, WetError};
use reverb_parameters::{DEFAULT_SMOOTHING_MS, ScalarId};

use crate::PassThrough;

/// Prepared reverb with independent dry path and bounded wet graph transitions.
/// Construction and graph reclamation remain independent of host and GUI.
#[derive(Debug)]
pub struct Reverb {
    wet: WetTransition,
    pending_retirement: Option<Box<PreparedWet>>,
    output: PassThrough,
    layout: BusLayout,
    rate: f32,
    mix: f32,
    mix_target: f32,
    mix_step: f32,
    mix_remaining: u32,
    modulation_depth: f32,
    modulation_target: f32,
}

impl Reverb {
    pub fn prepare(
        spec: PrepareSpec,
        config: &WetConfig,
        mix_percent: f32,
    ) -> Result<Self, WetError> {
        Self::from_prepared(spec, PreparedWet::prepare(spec, config)?, mix_percent)
    }

    pub fn from_prepared(
        spec: PrepareSpec,
        wet: Box<PreparedWet>,
        mix_percent: f32,
    ) -> Result<Self, WetError> {
        if !wet.matches_spec(spec) {
            return Err(WetError::InvalidParameter);
        }
        if ScalarId::Mix
            .spec()
            .validate(mix_percent, spec.sample_rate())
            .is_err()
        {
            return Err(WetError::InvalidParameter);
        }
        let output_spec = PrepareSpec::new(
            spec.sample_rate(),
            spec.max_block_size(),
            BusLayout::StereoToStereo,
        )
        .map_err(|_| WetError::InvalidParameter)?;
        Ok(Self {
            wet: WetTransition::new(wet),
            pending_retirement: None,
            output: PassThrough::new(output_spec),
            layout: spec.layout(),
            rate: spec.sample_rate(),
            mix: mix_percent / 100.0,
            mix_target: mix_percent / 100.0,
            mix_step: 0.0,
            mix_remaining: 0,
            modulation_depth: 1.0,
            modulation_target: 1.0,
        })
    }

    pub fn set_output_gain_db(&mut self, db: f32) {
        self.output.set_output_gain_db(db);
    }

    pub fn set_mix(&mut self, percent: f32) {
        if ScalarId::Mix.spec().validate(percent, self.rate).is_err()
            || percent / 100.0 == self.mix_target
        {
            return;
        }
        self.mix_target = percent / 100.0;
        self.mix_remaining = (self.rate * DEFAULT_SMOOTHING_MS / 1000.0).round() as u32;
        self.mix_step = (self.mix_target - self.mix) / self.mix_remaining as f32;
    }

    /// Master modulation depth, independent of persisted route depths.
    pub fn set_modulation_depth(&mut self, percent: f32) {
        if ScalarId::ModulationMasterDepth
            .spec()
            .validate(percent, self.rate)
            .is_ok()
        {
            self.modulation_target = percent / 100.0;
        }
    }

    pub fn set_host_tempo(&mut self, tempo: Option<f32>) {
        self.wet
            .set_tempo(tempo.filter(|bpm| bpm.is_finite() && *bpm > 0.0));
    }

    pub fn reset(&mut self) {
        self.wet.reset();
        self.output.reset();
        self.mix = self.mix_target;
        self.mix_remaining = 0;
        self.modulation_depth = self.modulation_target;
    }

    pub fn modulation_source_values(&self) -> [Option<f32>; crate::modulation::MAX_SOURCES] {
        self.wet.source_values()
    }

    pub fn transition_stage(&self) -> u32 {
        self.wet.transition_stage()
    }

    pub fn compensation(&self) -> f32 {
        self.wet.compensation()
    }
    pub fn faulted(&self) -> bool {
        self.wet.faulted()
    }

    pub fn fx_memory_bytes(&self) -> usize {
        self.wet.fx_memory_bytes()
    }

    pub fn secondary_network(&self) -> Option<&Network> {
        self.wet.secondary_network()
    }

    pub fn active_modules(&self) -> usize {
        self.wet.active_modules()
    }

    pub fn freeze_active(&self) -> bool {
        self.wet.freeze_active()
    }

    pub fn set_freeze(&mut self, settings: FreezeSettings) -> Result<(), FreezeError> {
        self.wet.set_freeze(settings)
    }

    pub fn network(&self) -> &Network {
        self.wet.network()
    }
    pub fn network_mut(&mut self) -> &mut Network {
        self.wet.network_mut()
    }

    /// Called on the audio thread at a block boundary. If the retirement slot
    /// is full, retain the old graph and defer the next change. Latest pending
    /// work remains control-owned until a slot is available.
    pub fn service_graph(&mut self, channel: &mut AudioHandoff<PreparedWet>, samples: u32) -> bool {
        if let Some(old) = self
            .pending_retirement
            .take()
            .or_else(|| self.wet.reclaim())
            && let Err(old) = channel.try_retire(old)
        {
            self.pending_retirement = Some(old);
            return false;
        }
        if self.wet.occupied() || !channel.retirement_available() {
            return false;
        }
        let mut next = channel.take_latest();
        let changed = self.wet.replace(&mut next, samples);
        if let Some(rejected) = next
            && let Err(rejected) = channel.try_retire(rejected)
        {
            self.pending_retirement = Some(rejected);
        }
        changed
    }

    /// Explicit ownership exchange for callers that already manage the queue.
    pub fn replace_wet(&mut self, next: &mut Option<Box<PreparedWet>>, samples: u32) -> bool {
        self.pending_retirement.is_none() && self.wet.replace(next, samples)
    }

    pub fn reclaim_wet(&mut self) -> Option<Box<PreparedWet>> {
        self.pending_retirement
            .take()
            .or_else(|| self.wet.reclaim())
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> [f32; 2] {
        let dry = [
            left,
            if self.layout == BusLayout::MonoToStereo {
                left
            } else {
                right
            },
        ]
        .map(|v| if v.is_finite() { v } else { 0.0 });
        // Keep wet state alive when mix is zero; mix automation must not
        // silently reset an existing tail.
        let step = 1000.0 / (self.rate * DEFAULT_SMOOTHING_MS);
        self.modulation_depth +=
            (self.modulation_target - self.modulation_depth).clamp(-step, step);
        let wet = self.wet.process(dry, self.modulation_depth);
        if self.mix_remaining > 0 {
            self.mix_remaining -= 1;
            self.mix += self.mix_step;
            if self.mix_remaining == 0 {
                self.mix = self.mix_target;
            }
        }
        let [l, r] = if self.mix == 0.0 {
            dry
        } else if self.mix == 1.0 {
            wet
        } else {
            [
                dry[0] * (1.0 - self.mix) + wet[0] * self.mix,
                dry[1] * (1.0 - self.mix) + wet[1] * self.mix,
            ]
        };
        self.output
            .process_frame(l, r)
            .map(|v| if v.is_finite() { v } else { 0.0 })
    }
}
