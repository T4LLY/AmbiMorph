//! Whole wet graph transition. The outer dry and gain paths remain single.
//! Prepared graphs and their destruction are exclusively control-side work.
use crate::chains::ChainAssignments;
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
}

#[derive(Debug)]
pub struct PreparedWet {
    path: WetPath,
    fx: WetFx,
    router: Option<Box<dyn WetRouter>>,
    rate: f32,
    layout: BusLayout,
}

impl PreparedWet {
    pub fn prepare(spec: PrepareSpec, config: &WetConfig) -> Result<Box<Self>, WetError> {
        Ok(Box::new(Self {
            path: WetPath::prepare(spec, config)?,
            fx: WetFx::default(),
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
        self.fx = WetFx::prepare(spec, chains)?;
        Ok(())
    }
    /// Control-side only; the installed router travels with the wet graph.
    pub fn install_router(&mut self, router: Box<dyn WetRouter>) {
        self.router = Some(router);
    }
    fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let pre = self.fx.pre(x);
        let wet = if let Some(router) = &mut self.router {
            let input = self.path.prepare_input(pre);
            let wet = router.process(&mut self.path, input);
            self.path
                .finish_output(wet.map(|v| if v.is_finite() { v } else { 0.0 }))
        } else {
            self.path.process(pre)
        };
        self.fx.finish(x, wet)
    }
    fn reset(&mut self) {
        self.path.reset();
        self.fx.reset();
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
    pristine: bool,
}

impl WetTransition {
    pub(crate) fn new(active: Box<PreparedWet>) -> Self {
        Self {
            active,
            old: None,
            remaining: 0,
            total: 0,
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
        self.active.path.active_modules()
    }
    pub(crate) fn freeze_active(&self) -> bool {
        self.active.path.freeze_active()
    }
    pub(crate) fn set_freeze(&mut self, settings: FreezeSettings) -> Result<(), FreezeError> {
        if self.remaining != 0 {
            return Err(FreezeError::TransitionBusy);
        }
        if self.active.router.is_some() && settings.mode != FreezeMode::Off {
            return Err(FreezeError::UnsupportedNetwork);
        }
        self.pristine = false;
        self.active.path.set_freeze(settings)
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
        if let Some(next) = next.take() {
            self.old = Some(std::mem::replace(&mut self.active, next));
            self.pristine = false;
            self.total = samples;
            self.remaining = samples;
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
    pub(crate) fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        if self.remaining == 0 {
            if self.pristine
                && x == [0.0; 2]
                && self.active.router.is_none()
                && self.active.fx.is_empty()
                && self.active.path.active_modules() == 0
                && !self.active.path.freeze_active()
                && !self.active.path.chain_transition_active()
            {
                return [0.0; 2];
            }
            self.pristine = false;
            return self.active.process(x);
        }
        let t = 1.0 - self.remaining as f32 / self.total as f32;
        self.remaining -= 1;
        // Preserve the original FDN-only policy. Hybrid replacement sends
        // new excitation only to the new graph; the old tail fades out.
        let old = self.old.as_mut().expect("transition invariant");
        let old_input = if old.router.is_some() || self.active.router.is_some() {
            [0.0; 2]
        } else {
            x.map(|v| v * (1.0 - t))
        };
        let a = old.process(old_input);
        let b = self.active.process(x);
        std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t)
    }
}
