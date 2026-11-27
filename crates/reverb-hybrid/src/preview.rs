//! Explicit Phase 8 trial. No file access or FFT preparation on the audio thread.
//! Embedding assets and mixed-route Freeze are explicit opt-in candidates.
pub use crate::er_tail::ErTailConfig;
use crate::er_tail::{TailDelay, frames};
use crate::{DualIr, IrPreparation, IrRoute, IrSlot, SlotState, prepare_converted_ir, prepare_ir};
pub use reverb_convolution::PrepareLimits;
use reverb_core::{audio::PrepareSpec, wet::WetPath};
use reverb_engine::transition::{PreparedWet, WetRouter};
use reverb_ir::{IrAsset, Mapping, ResampleGain};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OuterRoute {
    IrOnly,
    Parallel,
    IrThenFdn,
    FdnThenIr,
    ErTail(ErTailConfig),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewSlot {
    pub asset: Arc<IrAsset>,
    pub mapping: Mapping,
    pub gain: f32,
    /// Optional original and ordered edit recipe for re-editing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::asset_state::EditSource>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreviewConfig {
    pub route: OuterRoute,
    pub ir_route: IrRoute,
    pub slots: [Option<PreviewSlot>; 2],
    pub partitions: Vec<usize>,
    pub resample_radius: usize,
    pub resample_gain: ResampleGain,
    pub limits: PrepareLimits,
    pub max_work: u64,
    pub fdn_gain: f32,
    pub ir_gain: f32,
    /// Optional longer retirement crossfade; None keeps the existing host interval.
    pub retirement_fade_ms: Option<u32>,
    /// Explicit opt-in to embedding decoded samples in DAW/full/partial preset state.
    #[serde(default)]
    pub embed_in_state: bool,
    #[serde(default)]
    pub max_embedded_bytes: Option<usize>,
    /// Mixed routes: hold the existing FDN, stop new wet excitation; FIR remains finite.
    #[serde(default)]
    pub freeze_fdn: bool,
    /// Optional total live router buffer budget for active + retiring graphs.
    #[serde(default)]
    pub max_live_buffer_bytes: Option<usize>,
    /// Optional time to retain old output at unity before its retirement fade.
    #[serde(default)]
    pub retirement_hold_ms: Option<u32>,
}

impl PreviewConfig {
    /// Prepare on the control worker. `max_buffer_bytes` is shared by both
    /// slots of one graph; the existing handoff may temporarily hold two graphs.
    pub fn install(&self, spec: PrepareSpec, wet: &mut PreparedWet) -> Result<(), String> {
        if !self.fdn_gain.is_finite()
            || !self.ir_gain.is_finite()
            || self.resample_radius == 0
            || self.partitions.is_empty()
            || self.max_work == 0
            || spec.sample_rate().fract() != 0.0
        {
            return Err("Invalid preview parameters".into());
        }
        let rate = spec.sample_rate() as u32;
        let retirement_fade_samples = if let Some(ms) = self.retirement_fade_ms {
            let samples = frames(ms, rate)?;
            if samples > self.limits.max_ir_frames {
                return Err("Retirement fade exceeds frame limit".into());
            }
            u32::try_from(samples).map_err(|_| "Retirement fade exceeds sample range")?
        } else {
            0
        };
        let retirement_hold_samples = match self.retirement_hold_ms {
            Some(ms) => {
                let samples = frames(ms, rate)?;
                if samples > self.limits.max_ir_frames {
                    return Err("Retirement hold exceeds frame limit".into());
                }
                u32::try_from(samples).map_err(|_| "Retirement hold exceeds sample range")?
            }
            None => 0,
        };
        if retirement_hold_samples
            .checked_add(retirement_fade_samples.max((spec.sample_rate() * 0.05) as u32))
            .is_none()
        {
            return Err("Retirement interval exceeds sample range".into());
        }
        if self.freeze_fdn && self.route == OuterRoute::IrOnly {
            return Err("IR-only cannot hold an FDN".into());
        }
        self.validate_assets()?;
        let er_tail = if let OuterRoute::ErTail(config) = self.route {
            config.validate()?;
            if matches!(self.ir_route, IrRoute::AThenB | IrRoute::BThenA) {
                return Err("ER/Tail requires A, B or parallel IRs".into());
            }
            Some(config)
        } else {
            None
        };
        let selected = match self.ir_route {
            IrRoute::AOnly => [true, false],
            IrRoute::BOnly => [false, true],
            _ => [true, true],
        };
        let mut remaining = self.limits.max_buffer_bytes;
        let mut work_left = u128::from(self.max_work);
        let tail_delay = if let Some(config) = er_tail {
            let samples = frames(config.tail_delay_ms, rate)?;
            if samples > self.limits.max_ir_frames {
                return Err("FDN start delay exceeds frame limit".into());
            }
            work_left = work_left
                .checked_sub(samples as u128 * 2)
                .ok_or("FDN start delay work limit exceeded")?;
            let delay = TailDelay::prepare(samples, remaining)?;
            remaining = remaining
                .checked_sub(delay.buffer_bytes())
                .ok_or("FDN start delay buffer limit exceeded")?;
            delay
        } else {
            TailDelay::default()
        };
        let mut prepare = |i: usize| -> Result<IrSlot, String> {
            if !selected[i] {
                return Ok(IrSlot::new(0));
            }
            let slot = self.slots[i].as_ref().ok_or("Selected IR is not loaded")?;
            if !slot.gain.is_finite() {
                return Err("Invalid IR slot gain".into());
            }
            let frames = (slot.asset.frames() as u128 * u128::from(rate))
                .div_ceil(u128::from(slot.asset.sample_rate()));
            // Upper bound on SRC tap visits (same-rate copies use one visit).
            let support = if rate == slot.asset.sample_rate() {
                1
            } else {
                let radius = (self.resample_radius as u128
                    * u128::from(slot.asset.sample_rate().max(rate)))
                .div_ceil(u128::from(rate));
                radius.saturating_mul(2).saturating_add(1)
            };
            let work = frames
                .saturating_mul(support)
                .saturating_mul(slot.asset.channels().len() as u128);
            work_left = work_left
                .checked_sub(work)
                .ok_or("SRC work limit exceeded")?;
            let preparation = IrPreparation {
                target_rate: rate,
                resample_radius: self.resample_radius,
                resample_gain: self.resample_gain,
                mapping: slot.mapping,
                partitions: &self.partitions,
                limits: PrepareLimits {
                    max_ir_frames: self.limits.max_ir_frames,
                    max_buffer_bytes: remaining,
                },
            };
            let dsp = if let Some(config) = er_tail {
                let end = crate::er_tail::frames(config.end_ms, rate)?;
                if end as u128 > frames || end > self.limits.max_ir_frames {
                    return Err("ER window exceeds the selected IR or frame limit".into());
                }
                work_left = work_left
                    .checked_sub(end as u128 * slot.asset.channels().len() as u128)
                    .ok_or("ER window work limit exceeded")?;
                let converted = slot
                    .asset
                    .resample(
                        rate,
                        self.resample_radius,
                        self.limits.max_ir_frames,
                        self.resample_gain,
                    )
                    .map_err(|e| format!("IR conversion: {e:?}"))?;
                let early = config.window(&converted, self.limits.max_ir_frames)?;
                prepare_converted_ir(&early, preparation)
            } else {
                prepare_ir(&slot.asset, preparation)
            }
            .map_err(|e| format!("IR preparation: {e:?}"))?;
            if dsp.latency_samples() != 0 {
                return Err(
                    "Nonzero convolution latency is not supported by the current host policy"
                        .into(),
                );
            }
            let state = SlotState::convolution(dsp, slot.gain).ok_or("Invalid slot gain")?;
            let bytes = state.buffer_bytes();
            let result =
                IrSlot::with_initial(state, remaining).ok_or("IR buffer limit exceeded")?;
            remaining -= bytes;
            Ok(result)
        };
        let a = prepare(0)?;
        let b = prepare(1)?;
        let router = PreparedPreview {
            route: self.route,
            ir: DualIr::from_slots(self.ir_route, a, b),
            fdn_gain: self.fdn_gain,
            ir_gain: self.ir_gain,
            tail_delay,
            retirement_fade_samples,
            retirement_hold_samples,
            max_live_buffer_bytes: self.max_live_buffer_bytes,
            freeze_fdn: self.freeze_fdn,
        };
        if self
            .max_live_buffer_bytes
            .is_some_and(|limit| router.buffer_bytes() > limit)
        {
            return Err("Live router buffer limit exceeded".into());
        }
        wet.install_router(Box::new(router));
        Ok(())
    }
}

struct PreparedPreview {
    route: OuterRoute,
    ir: DualIr,
    fdn_gain: f32,
    ir_gain: f32,
    tail_delay: TailDelay,
    retirement_fade_samples: u32,
    retirement_hold_samples: u32,
    max_live_buffer_bytes: Option<usize>,
    freeze_fdn: bool,
}

impl std::fmt::Debug for PreparedPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreparedPreview")
            .field("route", &self.route)
            .finish_non_exhaustive()
    }
}

fn gain(x: [f32; 2], g: f32) -> [f32; 2] {
    x.map(|v| {
        let y = v * g;
        if y.is_finite() { y } else { 0.0 }
    })
}

impl WetRouter for PreparedPreview {
    fn process(&mut self, path: &mut WetPath, input: [f32; 2]) -> [f32; 2] {
        match self.route {
            OuterRoute::IrOnly => gain(self.ir.process_frame(input), self.ir_gain),
            OuterRoute::Parallel => {
                let a = gain(path.process_algorithmic(input), self.fdn_gain);
                let b = gain(self.ir.process_frame(input), self.ir_gain);
                std::array::from_fn(|i| a[i] + b[i])
            }
            OuterRoute::ErTail(_) => {
                let early = gain(self.ir.process_frame(input), self.ir_gain);
                let late = gain(
                    path.process_late_only(self.tail_delay.tick(input)),
                    self.fdn_gain,
                );
                std::array::from_fn(|i| early[i] + late[i])
            }
            OuterRoute::IrThenFdn => {
                let x = gain(self.ir.process_frame(input), self.ir_gain);
                gain(path.process_algorithmic(x), self.fdn_gain)
            }
            OuterRoute::FdnThenIr => {
                let x = gain(path.process_algorithmic(input), self.fdn_gain);
                gain(self.ir.process_frame(x), self.ir_gain)
            }
        }
    }
    fn reset(&mut self) {
        self.ir.reset();
        self.tail_delay.reset();
    }
    fn buffer_bytes(&self) -> usize {
        self.ir
            .buffer_bytes()
            .saturating_add(self.tail_delay.buffer_bytes())
    }
    fn retirement_fade_samples(&self) -> u32 {
        self.retirement_fade_samples
    }
    fn retirement_hold_samples(&self) -> u32 {
        self.retirement_hold_samples
    }
    fn live_buffer_limit(&self) -> Option<usize> {
        self.max_live_buffer_bytes
    }
    fn supports_fdn_freeze(&self) -> bool {
        self.freeze_fdn && self.route != OuterRoute::IrOnly
    }
}
