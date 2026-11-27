//! Prepared FDN with independently editable feedback chains. All main delay reads precede writes.
use crate::audio::PrepareSpec;
use crate::chain::{LineChain, PreparedChain};
use crate::decay::{DecayCurve, LineDecay};
use crate::delay::{Delay, DelayLengths, MAX_LINES};
use crate::diffusion::{Diffuser, DiffusionConfig};
use crate::freeze::{Freeze, FreezeError, FreezeMode, FreezeSettings};
use crate::spatial::SpatialConfig;
use crate::stability::{Fault, Guard};

#[derive(Clone, Debug)]
pub struct NetworkConfig {
    pub lengths: DelayLengths,
    pub diffusion: DiffusionConfig,
    pub decay: DecayCurve,
    pub spatial: SpatialConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkError {
    Delay,
    Diffusion,
    Decay,
    Spatial,
}

#[derive(Debug)]
pub struct Network {
    delays: Vec<Delay>,
    decay: Vec<LineDecay>,
    diffuser: Diffuser,
    spatial: SpatialConfig,
    chains: Vec<LineChain>,
    freeze: Freeze,
    freeze_supported: bool,
    guard: Guard,
    has_processed: bool,
}

fn finite_signal(x: f32) -> f32 {
    if x.is_finite() && !x.is_subnormal() {
        x
    } else {
        0.0
    }
}

impl Network {
    /// Control-side only. The caller must build replacement networks off the
    /// callback; whole-network transitions belong to reverb-engine.
    pub fn prepare(spec: PrepareSpec, config: &NetworkConfig) -> Result<Self, NetworkError> {
        let rate = spec.sample_rate();
        let lengths = config.lengths.samples();
        if config.lengths.sample_rate() != rate
            || lengths.iter().any(|&d| d == 0 || d > rate as usize)
        {
            return Err(NetworkError::Delay);
        }
        let decay = lengths
            .iter()
            .map(|&d| LineDecay::new(&config.decay, d, rate).ok_or(NetworkError::Decay))
            .collect::<Result<Vec<_>, _>>()?;
        let diffuser = Diffuser::new(&config.diffusion, lengths.len(), rate, config.decay.seconds)
            .ok_or(NetworkError::Diffusion)?;
        let spatial = config
            .spatial
            .prepare(lengths.len())
            .ok_or(NetworkError::Spatial)?;
        Ok(Self {
            delays: lengths.iter().map(|&d| Delay::new(d)).collect(),
            decay,
            diffuser,
            spatial,
            chains: (0..lengths.len()).map(|_| LineChain::new(rate)).collect(),
            freeze: Freeze::new(),
            freeze_supported: matches!(&config.diffusion, DiffusionConfig::Matrix)
                && config
                    .decay
                    .points
                    .iter()
                    .all(|p| p.bypass || p.ratio == 1.0),
            guard: Guard::default(),
            has_processed: false,
        })
    }

    /// Minimum static safety gain; 1 means no extra attenuation. This is not
    /// an RT60 measurement. Spectral/scattering combinations remain approximate.
    pub fn compensation(&self) -> f32 {
        self.decay
            .iter()
            .zip(&self.chains)
            .map(|(d, chain)| d.compensation * chain.active.compensation())
            .fold(1.0, f32::min)
    }

    pub fn faulted(&self) -> bool {
        self.guard.fault.is_some()
    }

    pub fn fault(&self) -> Option<Fault> {
        self.guard.fault
    }
    pub fn stored_main_energy(&self) -> f64 {
        self.guard.stored
    }
    pub fn set_energy_limit(&mut self, limit: Option<f64>) -> bool {
        self.guard.set_limit(limit)
    }
    pub fn mix_kernel(&self) -> crate::mix_kernel::MixKernel {
        self.diffuser.kernel()
    }
    pub fn force_scalar(&mut self, scalar: bool) {
        self.diffuser.force_scalar(scalar);
    }
    pub fn line_count(&self) -> usize {
        self.delays.len()
    }
    pub fn can_install_initial_chains(&self, spec: PrepareSpec) -> bool {
        !self.has_processed
            && !self.freeze.active()
            && self
                .chains
                .iter()
                .all(|c| c.active.rate() == spec.sample_rate() && !c.busy())
    }
    pub fn active_modules(&self) -> usize {
        self.chains.iter().map(LineChain::processing_modules).sum()
    }
    pub fn chain_delay_samples(&self, line: usize) -> Option<usize> {
        self.chains
            .get(line)
            .map(|c| c.active.additional_path_delay_samples())
    }
    pub fn chain_memory_bytes(&self) -> usize {
        self.chains.iter().map(LineChain::memory_bytes).sum()
    }

    /// Control-side initial assignment; no live state may be discarded here.
    pub fn install_initial_chain(
        &mut self,
        line: usize,
        chain: PreparedChain,
    ) -> Result<(), PreparedChain> {
        if !self.has_processed
            && !self.freeze.active()
            && let Some(slot) = self.chains.get_mut(line)
            && slot.active.rate() == chain.rate()
            && !slot.busy()
        {
            *slot.active = chain;
            return Ok(());
        }
        Err(chain)
    }

    /// Callback-safe ownership exchange. On rejection `next` is unchanged.
    pub fn replace_chain(
        &mut self,
        line: usize,
        next: &mut Option<Box<PreparedChain>>,
        samples: u32,
    ) -> bool {
        !self.faulted()
            && !self.freeze.active()
            && self
                .chains
                .get_mut(line)
                .is_some_and(|c| c.replace(next, samples))
    }

    pub fn can_replace_chain(&self, line: usize, next: &PreparedChain) -> bool {
        !self.faulted()
            && !self.freeze.active()
            && self
                .chains
                .get(line)
                .is_some_and(|c| !c.occupied() && c.active.rate() == next.rate())
    }

    /// A fault stops processing, so an in-flight chain cannot finish its fade.
    /// Make the old state reclaimable without clearing the fault or dropping it.
    pub fn finish_faulted_chain_transition(&mut self, line: usize) {
        if self.faulted()
            && let Some(chain) = self.chains.get_mut(line)
        {
            chain.finish_transition();
        }
    }

    pub fn chain_occupied(&self, line: usize) -> bool {
        self.chains.get(line).is_some_and(LineChain::occupied)
    }
    pub fn reclaim_chain(&mut self, line: usize) -> Option<Box<PreparedChain>> {
        self.chains.get_mut(line)?.reclaim()
    }

    pub fn validate_freeze(&self, settings: FreezeSettings) -> Result<(), FreezeError> {
        if settings.mode != FreezeMode::Off {
            if !self.freeze_supported || self.faulted() {
                return Err(FreezeError::UnsupportedNetwork);
            }
            if self.chains.iter().any(LineChain::busy) {
                return Err(FreezeError::TransitionBusy);
            }
            if self.chains.iter().any(|c| match settings.mode {
                FreezeMode::Static => c.active.active_modules() != 0,
                FreezeMode::Dynamic => !c.active.dynamic_freeze(),
                FreezeMode::Off => false,
            }) {
                return Err(FreezeError::IncompatibleChain);
            }
        }
        let mut candidate = self.freeze;
        candidate.set(settings)
    }

    pub fn set_freeze(&mut self, settings: FreezeSettings) -> Result<(), FreezeError> {
        self.validate_freeze(settings)?;
        self.freeze.set(settings)
    }

    pub fn chain_transition_active(&self) -> bool {
        self.chains.iter().any(LineChain::busy)
    }
    pub fn freeze_active(&self) -> bool {
        self.freeze.active()
    }
    pub fn freeze_amount(&self) -> f32 {
        self.freeze.amount()
    }

    pub fn reset(&mut self) {
        self.delays.iter_mut().for_each(Delay::reset);
        self.decay.iter_mut().for_each(LineDecay::reset);
        self.diffuser.reset();
        self.chains.iter_mut().for_each(LineChain::reset);
        self.guard.reset();
    }

    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.faulted() {
            // Complete a Freeze ramp even when this tank cannot emit audio.
            self.freeze.tick();
            return [0.0; 2];
        }
        self.has_processed = true;
        let input = input.map(finite_signal);
        let n = self.delays.len();
        let mut read = [0.0; MAX_LINES];
        for (value, delay) in read.iter_mut().zip(&self.delays) {
            *value = delay.read();
        }
        let output = self.spatial.collect(&read[..n]);
        let mut feedback = read;
        self.freeze.tick();
        for ((value, chain), filter) in feedback
            .iter_mut()
            .zip(&mut self.chains)
            .zip(&mut self.decay)
        {
            let processed = chain.process(*value);
            *value = self.freeze.decay_mix(processed, filter.tick(processed));
        }
        self.diffuser.process(&mut feedback[..n]);
        self.freeze.rotate(&mut feedback[..n]);
        let mut injection = [0.0; MAX_LINES];
        for (i, value) in injection[..n].iter_mut().enumerate() {
            *value = self.spatial.inject(i, input);
        }
        self.freeze
            .add_input(&mut feedback[..n], &injection[..n], &read[..n]);
        // Do not sanitize nonfinite feedback before the guard has seen it.
        for value in &mut feedback[..n] {
            if value.is_subnormal() {
                *value = 0.0;
            }
        }
        if !self.guard.check(&read[..n], &feedback[..n], &output) {
            // Stop the affected network. Reset/replacement is explicit.
            return [0.0; 2];
        }
        for (delay, value) in self.delays.iter_mut().zip(feedback) {
            delay.write(finite_signal(value));
        }
        output.map(finite_signal)
    }

    pub fn widen(&self, frame: [f32; 2]) -> [f32; 2] {
        self.spatial.widen(frame)
    }
}
