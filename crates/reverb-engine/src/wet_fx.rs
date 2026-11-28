//! Feed-forward FX: no feedback normalization; each channel owns its state.
use crate::chains::{ChainAssignments, ChainDefinition};
use crate::modulation::{Frame, FxPath, ModulationConfig, Target, offset};
use reverb_core::audio::PrepareSpec;
use reverb_core::module::PrepareError;
use reverb_effects::{StereoEffect, StereoParameter};

struct Slot {
    index: usize,
    processor: StereoEffect,
    parameters: &'static [StereoParameter],
    parameter_mask: u8,
    mix_modulated: bool,
    mix: f32,
}

#[derive(Default)]
struct StereoChain {
    slots: Vec<Slot>,
    mix: f32,
    mix_modulated: bool,
    has_base_slots: bool,
}

impl StereoChain {
    fn prepare(
        spec: PrepareSpec,
        chain: &ChainDefinition,
        path: FxPath,
        modulation: &ModulationConfig,
    ) -> Result<Self, PrepareError> {
        if chain.modules.len() > reverb_parameters::MAX_MODULES_PER_CHAIN
            || !(0.0..=1.0).contains(&chain.mix)
            || chain.modules.iter().any(|s| !(0.0..=1.0).contains(&s.mix))
        {
            return Err(PrepareError::InvalidParameter);
        }
        let mut result = Self::default();
        let mix_modulated = modulation.targets(Target::ChainMix(path));
        if chain.bypass || (chain.mix == 0.0 && !mix_modulated) {
            return Ok(result);
        }
        result.mix = chain.mix;
        result.mix_modulated = mix_modulated;
        for (index, slot) in chain.modules.iter().enumerate() {
            let mix_modulated = modulation.targets(Target::ModuleMix { path, slot: index });
            if slot.bypass || (slot.mix == 0.0 && !mix_modulated) {
                continue;
            }
            result.has_base_slots |= slot.mix > 0.0;
            let parameters = StereoParameter::for_effect(&slot.effect);
            let mut parameter_mask = 0_u8;
            for &parameter in parameters {
                if modulation.targets(Target::ModuleParameter {
                    path,
                    slot: index,
                    parameter,
                }) {
                    parameter_mask |= 1 << parameter.index();
                }
            }
            result.slots.push(Slot {
                index,
                processor: StereoEffect::prepare(&slot.effect, spec)?,
                parameters,
                parameter_mask,
                mix_modulated,
                mix: slot.mix,
            });
        }
        Ok(result)
    }

    fn wet(&mut self, mut x: [f32; 2], path: FxPath, frame: Option<&Frame<'_>>) -> ([f32; 2], f32) {
        let mut activity = 0.0_f32;
        for slot in &mut self.slots {
            // Prepared masks omit lookups for unassigned parameters. Even at
            // zero modulated mix, keep the processor's history advancing.
            let y = if let Some(frame) = frame
                && slot.parameter_mask != 0
            {
                let mut parameters = [0.0; StereoParameter::COUNT];
                for &parameter in slot.parameters {
                    if slot.parameter_mask & (1 << parameter.index()) != 0 {
                        parameters[parameter.index()] = frame.offset(Target::ModuleParameter {
                            path,
                            slot: slot.index,
                            parameter,
                        });
                    }
                }
                slot.processor.process_modulated(x, parameters)
            } else {
                slot.processor.process(x)
            };
            let mix = if slot.mix_modulated {
                (slot.mix
                    + offset(
                        frame,
                        Target::ModuleMix {
                            path,
                            slot: slot.index,
                        },
                    ))
                .clamp(0.0, 1.0)
            } else {
                slot.mix
            };
            activity = activity.max(mix);
            x = std::array::from_fn(|i| finite(x[i] * (1.0 - mix) + y[i] * mix));
        }
        (x, activity)
    }

    fn serial(&mut self, x: [f32; 2], path: FxPath, frame: Option<&Frame<'_>>) -> [f32; 2] {
        if self.slots.is_empty() {
            return x;
        }
        let (y, _) = self.wet(x, path, frame);
        let mix = self.effective_mix(path, frame);
        std::array::from_fn(|i| finite(x[i] * (1.0 - mix) + y[i] * mix))
    }

    fn effective_mix(&self, path: FxPath, frame: Option<&Frame<'_>>) -> f32 {
        if self.mix_modulated {
            (self.mix + offset(frame, Target::ChainMix(path))).clamp(0.0, 1.0)
        } else {
            self.mix
        }
    }

    fn reset(&mut self) {
        for slot in &mut self.slots {
            slot.processor.reset();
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
        modulation: &ModulationConfig,
    ) -> Result<Self, PrepareError> {
        let prepare = |index: Option<usize>, path| match index {
            Some(i) => StereoChain::prepare(
                spec,
                chains
                    .definitions
                    .get(i)
                    .ok_or(PrepareError::InvalidParameter)?,
                path,
                modulation,
            ),
            None => Ok(StereoChain::default()),
        };
        Ok(Self {
            pre: prepare(chains.pre, FxPath::Pre)?,
            post: prepare(chains.post, FxPath::Post)?,
            parallel: prepare(chains.parallel, FxPath::Parallel)?,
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
                        .map(|s| s.processor.info().memory_bytes)
                        .sum::<usize>()
            })
            .sum()
    }

    pub(crate) fn active_modules(&self) -> usize {
        self.pre.slots.len() + self.post.slots.len() + self.parallel.slots.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pre.slots.is_empty() && self.post.slots.is_empty() && self.parallel.slots.is_empty()
    }

    pub(crate) fn pre(&mut self, x: [f32; 2], frame: Option<&Frame<'_>>) -> [f32; 2] {
        self.pre.serial(x, FxPath::Pre, frame)
    }

    pub(crate) fn finish(
        &mut self,
        input: [f32; 2],
        wet: [f32; 2],
        frame: Option<&Frame<'_>>,
    ) -> [f32; 2] {
        let wet = self.post.serial(wet, FxPath::Post, frame);
        if self.parallel.slots.is_empty() {
            return wet;
        }
        let (texture, activity) = self.parallel.wet(input, FxPath::Parallel, frame);
        let mix = self.parallel.effective_mix(FxPath::Parallel, frame);
        // If every slot was originally at zero mix, fade in the newly
        // activated texture instead of suddenly adding an unprocessed input.
        let gain = if self.parallel.has_base_slots {
            mix
        } else {
            mix * activity
        };
        std::array::from_fn(|i| finite(wet[i] + texture[i] * gain))
    }

    pub(crate) fn reset(&mut self) {
        self.pre.reset();
        self.post.reset();
        self.parallel.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chains::EffectSlot;
    use crate::modulation::{Route, SourceConfig};
    use reverb_core::audio::BusLayout;
    use reverb_effects::{Effect, Texture};

    #[test]
    fn prepared_masks_only_mark_enabled_modulation_targets() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let chain = ChainDefinition {
            modules: vec![EffectSlot {
                effect: Effect::Texture(Texture::Spatial {
                    rate_hz: 0.2,
                    depth: 0.5,
                }),
                mix: 0.0,
                bypass: false,
            }],
            mix: 1.0,
            bypass: false,
        };
        let path = FxPath::Post;
        let route = |target, depth, bypass| Route {
            source: 0,
            target,
            depth,
            bypass,
        };
        let config = ModulationConfig {
            sources: vec![SourceConfig::default()],
            routes: vec![
                route(Target::ModuleMix { path, slot: 0 }, 0.5, false),
                route(
                    Target::ModuleParameter {
                        path,
                        slot: 0,
                        parameter: StereoParameter::DriftDepth,
                    },
                    0.5,
                    false,
                ),
                route(
                    Target::ModuleParameter {
                        path,
                        slot: 0,
                        parameter: StereoParameter::DriftRate,
                    },
                    0.5,
                    true,
                ),
                route(Target::ChainMix(path), 0.0, false),
            ],
        };
        let prepared = StereoChain::prepare(spec, &chain, path, &config).unwrap();
        assert!(!prepared.mix_modulated);
        assert_eq!(prepared.slots.len(), 1);
        assert!(prepared.slots[0].mix_modulated);
        assert_eq!(
            prepared.slots[0].parameter_mask,
            1 << StereoParameter::DriftDepth.index()
        );
        let inactive =
            StereoChain::prepare(spec, &chain, path, &ModulationConfig::default()).unwrap();
        assert!(inactive.slots.is_empty());
    }
}
