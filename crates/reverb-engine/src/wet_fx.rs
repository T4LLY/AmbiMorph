//! Feed-forward FX: no feedback normalization; each channel owns its state.
use crate::chains::{ChainAssignments, ChainDefinition};
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{ModuleDefinition, PrepareError, PreparedModule};

struct Slot {
    channels: [Box<dyn PreparedModule>; 2],
    mix: f32,
}

#[derive(Default)]
struct StereoChain {
    slots: Vec<Slot>,
    mix: f32,
}

impl StereoChain {
    fn prepare(spec: PrepareSpec, chain: &ChainDefinition) -> Result<Self, PrepareError> {
        if chain.modules.len() > reverb_parameters::MAX_MODULES_PER_CHAIN
            || !(0.0..=1.0).contains(&chain.mix)
            || chain.modules.iter().any(|s| !(0.0..=1.0).contains(&s.mix))
        {
            return Err(PrepareError::InvalidParameter);
        }
        let mut result = Self::default();
        if chain.bypass || chain.mix == 0.0 {
            return Ok(result);
        }
        result.mix = chain.mix;
        for slot in chain.modules.iter().filter(|s| !s.bypass && s.mix > 0.0) {
            result.slots.push(Slot {
                channels: [slot.effect.prepare(spec)?, slot.effect.prepare(spec)?],
                mix: slot.mix,
            });
        }
        Ok(result)
    }

    fn wet(&mut self, mut x: [f32; 2]) -> [f32; 2] {
        for slot in &mut self.slots {
            for (sample, processor) in x.iter_mut().zip(&mut slot.channels) {
                let y = processor.process(*sample);
                *sample = finite(*sample * (1.0 - slot.mix) + y * slot.mix);
            }
        }
        x
    }

    fn serial(&mut self, x: [f32; 2]) -> [f32; 2] {
        if self.slots.is_empty() {
            return x;
        }
        let y = self.wet(x);
        std::array::from_fn(|i| finite(x[i] * (1.0 - self.mix) + y[i] * self.mix))
    }

    fn reset(&mut self) {
        for slot in &mut self.slots {
            for channel in &mut slot.channels {
                channel.reset();
            }
        }
    }
}

fn finite(x: f32) -> f32 {
    if x.is_finite() && !x.is_subnormal() {
        x
    } else {
        0.0
    }
}

#[derive(Default)]
pub(crate) struct WetFx {
    pre: StereoChain,
    post: StereoChain,
    parallel: StereoChain,
}

impl std::fmt::Debug for WetFx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WetFx").finish_non_exhaustive()
    }
}

impl WetFx {
    pub(crate) fn prepare(
        spec: PrepareSpec,
        chains: &ChainAssignments,
    ) -> Result<Self, PrepareError> {
        let prepare = |index: Option<usize>| match index {
            Some(i) => StereoChain::prepare(
                spec,
                chains
                    .definitions
                    .get(i)
                    .ok_or(PrepareError::InvalidParameter)?,
            ),
            None => Ok(StereoChain::default()),
        };
        Ok(Self {
            pre: prepare(chains.pre)?,
            post: prepare(chains.post)?,
            parallel: prepare(chains.parallel)?,
        })
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        [&self.pre, &self.post, &self.parallel]
            .into_iter()
            .map(|chain| {
                chain.slots.capacity() * std::mem::size_of::<Slot>()
                    + chain
                        .slots
                        .iter()
                        .flat_map(|s| s.channels.iter())
                        .map(|m| m.info().memory_bytes)
                        .sum::<usize>()
            })
            .sum()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pre.slots.is_empty() && self.post.slots.is_empty() && self.parallel.slots.is_empty()
    }

    pub(crate) fn pre(&mut self, x: [f32; 2]) -> [f32; 2] {
        self.pre.serial(x)
    }

    pub(crate) fn finish(&mut self, input: [f32; 2], wet: [f32; 2]) -> [f32; 2] {
        let wet = self.post.serial(wet);
        if self.parallel.slots.is_empty() {
            return wet;
        }
        let texture = self.parallel.wet(input);
        std::array::from_fn(|i| finite(wet[i] + texture[i] * self.parallel.mix))
    }

    pub(crate) fn reset(&mut self) {
        self.pre.reset();
        self.post.reset();
        self.parallel.reset();
    }
}
