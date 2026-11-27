use reverb_convolution::{Convolver, Frame};
use reverb_engine::handoff::AudioHandoff;

/// Distinguish a wet-only bypass from disabling a slot. No dry path is mixed.
enum Mode {
    Convolution(Box<Convolver>),
    Bypass,
    Disabled,
}
pub struct SlotState {
    mode: Mode,
    gain: f32,
}
impl SlotState {
    pub fn convolution(dsp: Convolver, gain: f32) -> Option<Self> {
        gain.is_finite().then(|| Self {
            mode: Mode::Convolution(Box::new(dsp)),
            gain,
        })
    }
    pub fn bypass(gain: f32) -> Option<Self> {
        gain.is_finite().then_some(Self {
            mode: Mode::Bypass,
            gain,
        })
    }
    pub fn disabled() -> Self {
        Self {
            mode: Mode::Disabled,
            gain: 0.0,
        }
    }
    pub fn buffer_bytes(&self) -> usize {
        match &self.mode {
            Mode::Convolution(dsp) => dsp.buffer_bytes_upper_bound(),
            _ => 0,
        }
    }
    fn reset(&mut self) {
        if let Mode::Convolution(dsp) = &mut self.mode {
            dsp.reset();
        }
    }
    fn has_pending(&self) -> bool {
        matches!(&self.mode, Mode::Convolution(dsp) if dsp.has_pending())
    }
    fn process(&mut self, input: Frame) -> Frame {
        let output = match &mut self.mode {
            Mode::Convolution(dsp) => dsp.process_frame(input),
            Mode::Bypass => input,
            Mode::Disabled => [0.0; 2],
        };
        output.map(|x| {
            let y = x * self.gain;
            if y.is_finite() { y } else { 0.0 }
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceResult {
    Idle,
    Busy,
    Accepted,
    RejectedBudget,
}

/// One active and at most one fading/retiring state. The handoff provides one
/// pending and one retired state; endpoints must be destroyed off the callback.
/// The caller chooses the fade length and total resource policy explicitly.
pub struct IrSlot {
    active: Option<Box<SlotState>>,
    previous: Option<Box<SlotState>>,
    fade_total: usize,
    fade_left: usize,
    max_live_bytes: usize,
}
impl IrSlot {
    pub fn new(max_live_bytes: usize) -> Self {
        Self {
            active: None,
            previous: None,
            fade_total: 0,
            fade_left: 0,
            max_live_bytes,
        }
    }
    /// Install an initial state on the control side before streaming.
    pub fn with_initial(state: SlotState, max_live_bytes: usize) -> Option<Self> {
        if state.buffer_bytes() > max_live_bytes {
            return None;
        }
        let mut slot = Self::new(max_live_bytes);
        slot.active = Some(Box::new(state));
        Some(slot)
    }
    pub fn reset(&mut self) {
        if let Some(state) = &mut self.active {
            state.reset();
        }
        if let Some(state) = &mut self.previous {
            state.reset();
        }
        self.fade_left = 0;
    }
    pub fn live_buffer_bytes(&self) -> usize {
        self.active
            .as_ref()
            .map_or(0, |s| s.buffer_bytes())
            .saturating_add(self.previous.as_ref().map_or(0, |s| s.buffer_bytes()))
    }
    pub fn has_pending(&self) -> bool {
        self.fade_left != 0 || self.active.as_ref().is_some_and(|s| s.has_pending())
    }
    /// Call at a block boundary. No allocations, deallocations or blocking.
    /// Backpressure defers edits until a control-side retirement is reclaimed.
    pub fn service(
        &mut self,
        channel: &mut AudioHandoff<SlotState>,
        fade_samples: usize,
    ) -> ServiceResult {
        if self.fade_left != 0 {
            return ServiceResult::Busy;
        }
        if let Some(old) = self.previous.take()
            && let Err(old) = channel.try_retire(old)
        {
            self.previous = Some(old);
            return ServiceResult::Busy;
        }
        if !channel.retirement_available() {
            return ServiceResult::Busy;
        }
        let Some(next) = channel.take_latest() else {
            return ServiceResult::Idle;
        };
        if next.buffer_bytes() > self.max_live_bytes.saturating_sub(self.live_buffer_bytes()) {
            // A rejected graph still belongs to the control thread. Keep it
            // locally if retirement becomes unavailable for any reason.
            if let Err(next) = channel.try_retire(next) {
                self.previous = Some(next);
            }
            return ServiceResult::RejectedBudget;
        }
        self.previous = self.active.replace(next);
        self.fade_total = if self.previous.is_some() {
            fade_samples
        } else {
            0
        };
        self.fade_left = self.fade_total;
        ServiceResult::Accepted
    }
    pub fn process_frame(&mut self, input: Frame) -> Frame {
        let current = self.active.as_mut().map_or([0.0; 2], |s| s.process(input));
        if self.fade_left == 0 {
            return current;
        }
        let old = self
            .previous
            .as_mut()
            .map_or([0.0; 2], |s| s.process([0.0; 2]));
        // Only the new graph receives new input. The old finite tail is
        // faded out over the caller-supplied interval, not silently frozen.
        let old_gain = self.fade_left as f32 / self.fade_total as f32;
        self.fade_left -= 1;
        let new_gain = 1.0 - old_gain;
        [
            old[0] * old_gain + current[0] * new_gain,
            old[1] * old_gain + current[1] * new_gain,
        ]
        .map(|v| if v.is_finite() { v } else { 0.0 })
    }
}
