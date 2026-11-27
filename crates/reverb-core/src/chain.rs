//! Prepared feedback chains. Definitions and allocations stay on the control side.
use crate::audio::PrepareSpec;
use crate::module::{GainEvidence, ModuleDefinition, PrepareError, PreparedModule};
use reverb_parameters::MAX_MODULES_PER_CHAIN;

pub struct ModuleSlot<'a> {
    pub definition: &'a dyn ModuleDefinition,
    pub mix: f32,
    pub bypass: bool,
}

struct ActiveModule {
    module: Box<dyn PreparedModule>,
    mix: f32,
    gain: f32,
}

pub struct PreparedChain {
    modules: Vec<ActiveModule>,
    mix: f32,
    rate: f32,
    compensation: f32,
    memory_bytes: usize,
    delay_samples: usize,
    dynamic_freeze: bool,
}

impl std::fmt::Debug for PreparedChain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedChain")
            .field("modules", &self.modules.len())
            .field("compensation", &self.compensation)
            .finish_non_exhaustive()
    }
}

impl PreparedChain {
    pub fn prepare(
        spec: PrepareSpec,
        slots: &[ModuleSlot<'_>],
        mix: f32,
        bypass: bool,
    ) -> Result<Self, PrepareError> {
        if slots.len() > MAX_MODULES_PER_CHAIN
            || !(0.0..=1.0).contains(&mix)
            || slots.iter().any(|s| !(0.0..=1.0).contains(&s.mix))
        {
            return Err(PrepareError::InvalidParameter);
        }
        let mut result = Self::empty(spec.sample_rate());
        result.mix = mix;
        if bypass || mix == 0.0 {
            return Ok(result);
        }
        for slot in slots.iter().filter(|s| !s.bypass && s.mix > 0.0) {
            let module = slot.definition.prepare(spec)?;
            let info = module.info();
            let bound = match info.gain_evidence {
                GainEvidence::FixedLinearL2 { upper_bound } => upper_bound,
                GainEvidence::SampleContractive => 1.0,
                GainEvidence::TimeVaryingL2 { upper_bound } => upper_bound,
                _ => return Err(PrepareError::UnverifiedSafety),
            };
            if !bound.is_finite() || bound < 0.0 {
                return Err(PrepareError::UnverifiedSafety);
            }
            let gain = if bound > 1.0 {
                (1.0 - 1e-6) / bound
            } else {
                1.0
            };
            result.compensation *= (1.0 - slot.mix) + slot.mix * gain;
            result.memory_bytes = result.memory_bytes.saturating_add(info.memory_bytes);
            result.delay_samples = result
                .delay_samples
                .saturating_add(info.additional_path_delay_samples);
            result.dynamic_freeze &= matches!(info.gain_evidence, GainEvidence::SampleContractive)
                && matches!(
                    info.freeze,
                    crate::module::FreezeCompatibility::Both
                        | crate::module::FreezeCompatibility::DynamicOnly
                );
            result.modules.push(ActiveModule {
                module,
                mix: slot.mix,
                gain,
            });
        }
        result.memory_bytes = result
            .memory_bytes
            .saturating_add(result.modules.capacity() * std::mem::size_of::<ActiveModule>());
        result.compensation = (1.0 - mix) + mix * result.compensation;
        Ok(result)
    }

    pub(crate) fn empty(rate: f32) -> Self {
        Self {
            modules: Vec::new(),
            mix: 1.0,
            rate,
            compensation: 1.0,
            memory_bytes: 0,
            delay_samples: 0,
            dynamic_freeze: true,
        }
    }

    /// Mix-weighted static attenuation indicator, not measured signal gain.
    pub fn compensation(&self) -> f32 {
        self.compensation
    }
    pub fn memory_bytes(&self) -> usize {
        self.memory_bytes
    }
    pub fn additional_path_delay_samples(&self) -> usize {
        self.delay_samples
    }
    pub fn active_modules(&self) -> usize {
        self.modules.len()
    }
    pub(crate) fn rate(&self) -> f32 {
        self.rate
    }
    pub(crate) fn dynamic_freeze(&self) -> bool {
        self.dynamic_freeze
    }

    pub fn reset(&mut self) {
        for slot in &mut self.modules {
            slot.module.reset();
        }
    }

    pub fn process(&mut self, input: f32) -> f32 {
        if self.modules.is_empty() {
            return input;
        }
        let mut x = input;
        for slot in &mut self.modules {
            let wet = slot.module.process(x) * slot.gain;
            // Propagate faults to the network guard, even at partial wet mix.
            if !wet.is_finite() {
                return wet;
            }
            x = if slot.mix == 1.0 {
                wet
            } else {
                x * (1.0 - slot.mix) + wet * slot.mix
            };
        }
        if self.mix == 1.0 {
            x
        } else {
            input * (1.0 - self.mix) + x * self.mix
        }
    }
}

/// A local transition retains the old chain until the control side reclaims it.
/// The sqrt splitter/combiner bounds energy even for time-varying weights:
/// both branches receive a partition of input energy, and output recombination
/// has norm one. Simply crossfading two stateful outputs does not prove this.
#[derive(Debug)]
pub(crate) struct LineChain {
    pub(crate) active: Box<PreparedChain>,
    old: Option<Box<PreparedChain>>,
    remaining: u32,
    total: u32,
}

impl LineChain {
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            active: Box::new(PreparedChain::empty(rate)),
            old: None,
            remaining: 0,
            total: 0,
        }
    }

    pub(crate) fn replace(&mut self, next: &mut Option<Box<PreparedChain>>, samples: u32) -> bool {
        if self.old.is_some()
            || samples == 0
            || !next
                .as_ref()
                .is_some_and(|c| c.rate() == self.active.rate())
        {
            return false;
        }
        if let Some(next) = next.take() {
            self.old = Some(std::mem::replace(&mut self.active, next));
            self.remaining = samples;
            self.total = samples;
            true
        } else {
            false
        }
    }

    pub(crate) fn finish_transition(&mut self) {
        self.remaining = 0;
    }

    pub(crate) fn reclaim(&mut self) -> Option<Box<PreparedChain>> {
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
    }

    pub(crate) fn processing_modules(&self) -> usize {
        self.active.active_modules()
            + if self.remaining > 0 {
                self.old.as_deref().map_or(0, PreparedChain::active_modules)
            } else {
                0
            }
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        self.active.memory_bytes() + self.old.as_deref().map_or(0, PreparedChain::memory_bytes)
    }

    pub(crate) fn occupied(&self) -> bool {
        self.old.is_some()
    }
    pub(crate) fn busy(&self) -> bool {
        self.remaining != 0
    }

    pub(crate) fn process(&mut self, x: f32) -> f32 {
        if self.remaining == 0 {
            return self.active.process(x);
        }
        let t = 1.0 - self.remaining as f32 / self.total as f32;
        let a = (1.0 - t).sqrt();
        let b = t.sqrt();
        self.remaining -= 1;
        let old = self
            .old
            .as_mut()
            .expect("transition invariant")
            .process(a * x);
        let new = self.active.process(b * x);
        a * old + b * new
    }
}
