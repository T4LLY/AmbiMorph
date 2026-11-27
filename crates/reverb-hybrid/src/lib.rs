//! Prepared IR routing and candidate Phase 8 wet integration.
pub mod alignment;
pub mod asset_state;
mod er_tail;
pub mod preview;
pub mod render;
mod slot;
use reverb_convolution::{Convolver, Frame, Matrix, PrepareError, PrepareLimits};
use reverb_ir::{IrAsset, IrError, Mapping, ResampleGain};
pub use slot::{IrSlot, ServiceResult, SlotState};

#[derive(Clone, Copy, Debug)]
pub struct IrPreparation<'a> {
    pub target_rate: u32,
    pub resample_radius: usize,
    pub resample_gain: ResampleGain,
    pub mapping: Mapping,
    pub partitions: &'a [usize],
    pub limits: PrepareLimits,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreparationError {
    Asset(IrError),
    Dsp(PrepareError),
}
/// Control-side only. Keep the original asset in the calling asset manager.
pub fn prepare_ir(
    asset: &IrAsset,
    config: IrPreparation<'_>,
) -> Result<Convolver, PreparationError> {
    let converted = asset
        .resample(
            config.target_rate,
            config.resample_radius,
            config.limits.max_ir_frames,
            config.resample_gain,
        )
        .map_err(PreparationError::Asset)?;
    prepare_converted_ir(&converted, config)
}

fn prepare_converted_ir(
    converted: &IrAsset,
    config: IrPreparation<'_>,
) -> Result<Convolver, PreparationError> {
    let [ll, lr, rl, rr] = config
        .mapping
        .paths(converted)
        .map_err(PreparationError::Asset)?;
    let matrix = match config.mapping {
        Mapping::MonoToStereo { .. } => Matrix::mono_to_stereo(ll, rl),
        Mapping::Stereo { .. } => Matrix::stereo(ll, rr),
        Mapping::TrueStereo { .. } => Matrix::true_stereo(ll, lr, rl, rr),
    };
    Convolver::prepare_nonuniform(matrix, config.partitions, config.limits)
        .map_err(PreparationError::Dsp)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum IrRoute {
    AOnly,
    BOnly,
    Parallel,
    AThenB,
    BThenA,
}

/// The route is immutable during streaming in this candidate. Phase 8 will
/// specify route changes, alignment, input mapping and full host integration.
pub struct DualIr {
    route: IrRoute,
    a: IrSlot,
    b: IrSlot,
}
impl DualIr {
    pub fn new(route: IrRoute, max_live_bytes_per_slot: usize) -> Self {
        Self {
            route,
            a: IrSlot::new(max_live_bytes_per_slot),
            b: IrSlot::new(max_live_bytes_per_slot),
        }
    }
    pub fn from_slots(route: IrRoute, a: IrSlot, b: IrSlot) -> Self {
        Self { route, a, b }
    }
    pub fn reset(&mut self) {
        self.a.reset();
        self.b.reset();
    }
    pub fn buffer_bytes(&self) -> usize {
        self.a
            .live_buffer_bytes()
            .saturating_add(self.b.live_buffer_bytes())
    }
    pub fn a_mut(&mut self) -> &mut IrSlot {
        &mut self.a
    }
    pub fn b_mut(&mut self) -> &mut IrSlot {
        &mut self.b
    }
    pub fn route(&self) -> IrRoute {
        self.route
    }
    pub fn latency_samples(&self) -> usize {
        0
    }
    pub fn has_pending(&self) -> bool {
        match self.route {
            IrRoute::AOnly => self.a.has_pending(),
            IrRoute::BOnly => self.b.has_pending(),
            _ => self.a.has_pending() || self.b.has_pending(),
        }
    }
    pub fn process_frame(&mut self, input: Frame) -> Frame {
        match self.route {
            IrRoute::AOnly => self.a.process_frame(input),
            IrRoute::BOnly => self.b.process_frame(input),
            IrRoute::Parallel => {
                let a = self.a.process_frame(input);
                let b = self.b.process_frame(input);
                [a[0] + b[0], a[1] + b[1]].map(|v| if v.is_finite() { v } else { 0.0 })
            }
            IrRoute::AThenB => self.b.process_frame(self.a.process_frame(input)),
            IrRoute::BThenA => self.a.process_frame(self.b.process_frame(input)),
        }
    }
    pub fn process(&mut self, frames: &mut [Frame]) {
        for frame in frames {
            *frame = self.process_frame(*frame);
        }
    }
}
