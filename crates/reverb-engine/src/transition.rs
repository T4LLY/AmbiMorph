//! Whole wet graph transition. The outer dry and gain paths remain single.
//! Prepared graphs and their destruction are exclusively control-side work.
use crate::chains::ChainAssignments;
use crate::modulation::{ModulationConfig, Modulator, Target, offset};
use crate::wet_fx::WetFx;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::freeze::{FreezeError, FreezeMode, FreezeSettings};
use reverb_core::network::Network;
use reverb_core::wet::{WetConfig, WetError, WetPath};

/// Optional prepared outer wet router. Implementations must not allocate,
/// deallocate, lock or perform I/O in process/reset; no dependency on FFT here.
/// Only zero-extra-latency processors are supported by this integration.
pub trait WetRouter: std::fmt::Debug + Send {
    fn process(&mut self, path: &mut WetPath, input: [f32; 2]) -> [f32; 2];
    fn reset(&mut self);
    fn buffer_bytes(&self) -> usize;
    /// Optional explicitly requested graph fade, in samples, when retiring.
    fn retirement_fade_samples(&self) -> u32 {
        0
    }
    fn retirement_hold_samples(&self) -> u32 {
        0
    }
    fn live_buffer_limit(&self) -> Option<usize> {
        None
    }
    fn supports_fdn_freeze(&self) -> bool {
        false
    }
}

#[derive(Debug)]
pub struct PreparedWet {
    path: WetPath,
    fx: WetFx,
    modulation: Option<Modulator>,
    router: Option<Box<dyn WetRouter>>,
    rate: f32,
    layout: BusLayout,
}

impl PreparedWet {
    pub fn prepare(spec: PrepareSpec, config: &WetConfig) -> Result<Box<Self>, WetError> {
        Ok(Box::new(Self {
            path: WetPath::prepare(spec, config)?,
            fx: WetFx::default(),
            modulation: None,
            router: None,
            rate: spec.sample_rate(),
            layout: spec.layout(),
        }))
    }
    pub fn install_wet_fx(
        &mut self,
        spec: PrepareSpec,
        chains: &ChainAssignments,
    ) -> Result<(), reverb_core::module::PrepareError> {
        self.fx = WetFx::prepare(spec, chains, &ModulationConfig::default())?;
        self.modulation = None;
        Ok(())
    }
    /// Prepare the shared source bank and feed-forward FX together, off audio.
    pub fn install_modulation(
        &mut self,
        spec: PrepareSpec,
        chains: &ChainAssignments,
        config: &ModulationConfig,
    ) -> Result<(), String> {
        if !self.matches_spec(spec) {
            return Err("Modulation preparation spec mismatch".into());
        }
        let modulation = Modulator::prepare(config, chains, spec.sample_rate())?;
        let fx = WetFx::prepare(spec, chains, config).map_err(|e| format!("Wet FX: {e:?}"))?;
        self.fx = fx;
        self.modulation = modulation;
        Ok(())
    }
    fn set_tempo(&mut self, tempo: Option<f32>) {
        if let Some(modulation) = &mut self.modulation {
            modulation.set_tempo(tempo);
        }
    }
    /// Control-side only; the installed router travels with the wet graph.
    pub fn install_router(&mut self, router: Box<dyn WetRouter>) {
        self.router = Some(router);
    }
    fn process(&mut self, x: [f32; 2], depth: f32) -> [f32; 2] {
        let frame = self.modulation.as_mut().map(|m| m.advance(x, depth));
        let frame = frame.as_ref();
        // Only opt-in hybrid routes gate external excitation. The existing
        // algorithmic Freeze behaviour is unchanged. Existing FX/IR histories
        // continue to be clocked; FDN->IR continues filtering the held FDN.
        let x = if self.router.is_some() {
            let gain = 1.0 - self.path.network().freeze_amount();
            x.map(|v| v * gain)
        } else {
            x
        };
        let input_gain = (1.0 + offset(frame, Target::WetInput)).clamp(0.0, 2.0);
        let x = x.map(|v| v * input_gain);
        let pre = self.fx.pre(x, frame);
        let wet = if let Some(router) = &mut self.router {
            let input = self.path.prepare_input(pre);
            let wet = router.process(&mut self.path, input);
            self.path
                .finish_output(wet.map(|v| if v.is_finite() { v } else { 0.0 }))
        } else {
            self.path.process(pre)
        };
        let wet = self.fx.finish(x, wet, frame);
        let width = (1.0 + offset(frame, Target::WetWidth)).clamp(0.0, 2.0);
        let wet = if width == 1.0 {
            wet
        } else {
            let mid = 0.5 * wet[0] + 0.5 * wet[1];
            let side = (0.5 * wet[0] - 0.5 * wet[1]) * width;
            [mid + side, mid - side]
        };
        let gain = (1.0 + offset(frame, Target::WetOutput)).clamp(0.0, 2.0);
        wet.map(|v| v * gain)
    }
    fn reset(&mut self) {
        self.path.reset();
        self.fx.reset();
        if let Some(modulation) = &mut self.modulation {
            modulation.reset();
        }
        if let Some(router) = &mut self.router {
            router.reset();
        }
    }
    pub(crate) fn matches_spec(&self, spec: PrepareSpec) -> bool {
        self.rate == spec.sample_rate() && self.layout == spec.layout()
    }
    pub fn network(&self) -> &Network {
        self.path.network()
    }
    pub fn network_mut(&mut self) -> &mut Network {
        self.path.network_mut()
    }
    pub fn secondary_network(&self) -> Option<&Network> {
        self.path.secondary_network()
    }
    pub fn secondary_network_mut(&mut self) -> Option<&mut Network> {
        self.path.secondary_network_mut()
    }
    fn memory_bytes(&self) -> usize {
        self.fx.memory_bytes()
            + self.modulation.as_ref().map_or(0, Modulator::memory_bytes)
            + self.path.chain_memory_bytes()
            + self.router.as_ref().map_or(0, |r| r.buffer_bytes())
    }
}

#[derive(Debug)]
pub(crate) struct WetTransition {
    active: Box<PreparedWet>,
    old: Option<Box<PreparedWet>>,
    remaining: u32,
    total: u32,
    hold: u32,
    elapsed: u32,
    pristine: bool,
}

impl WetTransition {
    pub(crate) fn new(active: Box<PreparedWet>) -> Self {
        Self {
            active,
            old: None,
            remaining: 0,
            total: 0,
            hold: 0,
            elapsed: 0,
            pristine: true,
        }
    }
    pub(crate) fn network(&self) -> &Network {
        self.active.network()
    }
    pub(crate) fn network_mut(&mut self) -> &mut Network {
        self.pristine = false;
        self.active.network_mut()
    }
    pub(crate) fn fx_memory_bytes(&self) -> usize {
        self.active.memory_bytes() + self.old.as_deref().map_or(0, PreparedWet::memory_bytes)
    }
    pub(crate) fn secondary_network(&self) -> Option<&Network> {
        self.active.secondary_network()
    }
    pub(crate) fn compensation(&self) -> f32 {
        self.active.path.compensation()
    }
    pub(crate) fn faulted(&self) -> bool {
        self.active.path.faulted()
    }
    pub(crate) fn active_modules(&self) -> usize {
        self.active.path.active_modules() + self.active.fx.active_modules()
    }
    pub(crate) fn freeze_active(&self) -> bool {
        self.active.path.freeze_active()
    }
    pub(crate) fn set_freeze(&mut self, settings: FreezeSettings) -> Result<(), FreezeError> {
        if self.remaining != 0 {
            return Err(FreezeError::TransitionBusy);
        }
        if self
            .active
            .router
            .as_ref()
            .is_some_and(|r| !r.supports_fdn_freeze())
        {
            return if settings.mode == FreezeMode::Off {
                Ok(())
            } else {
                Err(FreezeError::UnsupportedNetwork)
            };
        }
        self.pristine = false;
        self.active.path.set_freeze(settings)
    }
    pub(crate) fn source_values(&self) -> [Option<f32>; crate::modulation::MAX_SOURCES] {
        self.active.modulation.as_ref().map_or(
            [None; crate::modulation::MAX_SOURCES],
            Modulator::source_values,
        )
    }
    /// 0 idle, 1 old graph held, 2 graph fading, 3 line chain fading.
    pub(crate) fn transition_stage(&self) -> u32 {
        if self.remaining != 0 {
            if self.elapsed < self.hold { 1 } else { 2 }
        } else if self.active.path.chain_transition_active() {
            3
        } else {
            0
        }
    }
    pub(crate) fn occupied(&self) -> bool {
        self.old.is_some()
    }
    pub(crate) fn replace(&mut self, next: &mut Option<Box<PreparedWet>>, samples: u32) -> bool {
        if self.old.is_some()
            || self.freeze_active()
            || samples == 0
            || !next
                .as_ref()
                .is_some_and(|n| n.rate == self.active.rate && n.layout == self.active.layout)
        {
            return false;
        }
        let candidate = next.as_ref().expect("validated next graph");
        let bytes = self
            .active
            .router
            .as_ref()
            .map_or(0, |r| r.buffer_bytes())
            .saturating_add(candidate.router.as_ref().map_or(0, |r| r.buffer_bytes()));
        if candidate
            .router
            .as_ref()
            .and_then(|r| r.live_buffer_limit())
            .is_some_and(|limit| bytes > limit)
        {
            return false;
        }
        let hold = self
            .active
            .router
            .as_ref()
            .map_or(0, |r| r.retirement_hold_samples());
        let samples = samples.max(
            self.active
                .router
                .as_ref()
                .map_or(0, |r| r.retirement_fade_samples()),
        );
        let Some(interval) = samples.checked_add(hold) else {
            return false;
        };
        if let Some(next) = next.take() {
            self.old = Some(std::mem::replace(&mut self.active, next));
            self.pristine = false;
            self.total = samples;
            self.hold = hold;
            self.elapsed = 0;
            self.remaining = interval;
            true
        } else {
            false
        }
    }
    pub(crate) fn reclaim(&mut self) -> Option<Box<PreparedWet>> {
        if self.remaining == 0 {
            self.old.take()
        } else {
            None
        }
    }
    pub(crate) fn reset(&mut self) {
        self.active.reset();
        if let Some(old) = &mut self.old {
            old.reset();
        }
        self.remaining = 0;
        self.pristine = true;
    }
    pub(crate) fn set_tempo(&mut self, tempo: Option<f32>) {
        self.active.set_tempo(tempo);
        if let Some(old) = &mut self.old {
            old.set_tempo(tempo);
        }
    }
    pub(crate) fn process(&mut self, x: [f32; 2], depth: f32) -> [f32; 2] {
        if self.remaining == 0 {
            if self.pristine
                && x == [0.0; 2]
                && self.active.router.is_none()
                && self.active.fx.is_empty()
                && self.active.modulation.is_none()
                && self.active.path.active_modules() == 0
                && !self.active.path.freeze_active()
                && !self.active.path.chain_transition_active()
            {
                return [0.0; 2];
            }
            self.pristine = false;
            return self.active.process(x, depth);
        }
        let t = if self.hold == 0 {
            1.0 - self.remaining as f32 / self.total as f32
        } else {
            (self.elapsed as f32 / self.total as f32).min(1.0)
        };
        let old_t = if self.hold == 0 {
            t
        } else {
            (self.elapsed.saturating_sub(self.hold) as f32 / self.total as f32).min(1.0)
        };
        self.elapsed += 1;
        self.remaining -= 1;
        // Preserve the original FDN-only policy. Hybrid replacement sends
        // new excitation only to the new graph; the old tail fades out.
        let old = self.old.as_mut().expect("transition invariant");
        let old_input = if old.router.is_some() || self.active.router.is_some() {
            [0.0; 2]
        } else {
            x.map(|v| v * (1.0 - t))
        };
        let a = old.process(old_input, depth);
        let b = self.active.process(x, depth);
        std::array::from_fn(|i| a[i] * (1.0 - old_t) + b[i] * t)
    }
}
