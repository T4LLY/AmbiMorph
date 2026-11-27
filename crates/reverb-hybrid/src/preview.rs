//! Explicit, session-only Phase 8 trial. No file access or FFT preparation
//! on the audio thread, and no persistent asset policy is assumed here.
use crate::{DualIr, IrPreparation, IrRoute, IrSlot, SlotState, prepare_ir};
pub use reverb_convolution::PrepareLimits;
use reverb_core::{audio::PrepareSpec, wet::WetPath};
use reverb_engine::transition::{PreparedWet, WetRouter};
use reverb_ir::{IrAsset, Mapping, ResampleGain};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OuterRoute {
    IrOnly,
    Parallel,
    IrThenFdn,
    FdnThenIr,
}

#[derive(Clone, Debug)]
pub struct PreviewSlot {
    pub asset: Arc<IrAsset>,
    pub mapping: Mapping,
    pub gain: f32,
}

#[derive(Clone, Debug)]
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
        let selected = match self.ir_route {
            IrRoute::AOnly => [true, false],
            IrRoute::BOnly => [false, true],
            _ => [true, true],
        };
        let mut remaining = self.limits.max_buffer_bytes;
        let mut work_left = u128::from(self.max_work);
        let mut prepare = |i: usize| -> Result<IrSlot, String> {
            if !selected[i] {
                return Ok(IrSlot::new(0));
            }
            let slot = self.slots[i].as_ref().ok_or("Selected IR is not loaded")?;
            if !slot.gain.is_finite() {
                return Err("Invalid IR slot gain".into());
            }
            let rate = spec.sample_rate() as u32;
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
            let dsp = prepare_ir(
                &slot.asset,
                IrPreparation {
                    target_rate: rate,
                    resample_radius: self.resample_radius,
                    resample_gain: self.resample_gain,
                    mapping: slot.mapping,
                    partitions: &self.partitions,
                    limits: PrepareLimits {
                        max_ir_frames: self.limits.max_ir_frames,
                        max_buffer_bytes: remaining,
                    },
                },
            )
            .map_err(|e| format!("IR preparation: {e:?}"))?;
            let state = SlotState::convolution(dsp, slot.gain).ok_or("Invalid slot gain")?;
            let bytes = state.buffer_bytes();
            let result =
                IrSlot::with_initial(state, remaining).ok_or("IR buffer limit exceeded")?;
            remaining -= bytes;
            Ok(result)
        };
        let a = prepare(0)?;
        let b = prepare(1)?;
        wet.install_router(Box::new(PreparedPreview {
            route: self.route,
            ir: DualIr::from_slots(self.ir_route, a, b),
            fdn_gain: self.fdn_gain,
            ir_gain: self.ir_gain,
        }));
        Ok(())
    }
}

struct PreparedPreview {
    route: OuterRoute,
    ir: DualIr,
    fdn_gain: f32,
    ir_gain: f32,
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
    }
    fn buffer_bytes(&self) -> usize {
        self.ir.buffer_bytes()
    }
}
