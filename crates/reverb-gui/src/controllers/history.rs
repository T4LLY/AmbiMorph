//! Operation-level history on top of the preset crate's validated History.
//! One gesture (pointer press to release) produces at most one entry.
use reverb_core::audio::PrepareSpec;
use reverb_presets::{History, Settings};

#[derive(Default)]
pub(crate) struct OperationHistory {
    inner: History,
    gesture_recorded: bool,
}

impl OperationHistory {
    /// Records `previous` unless this gesture already produced an entry.
    pub fn record(&mut self, previous: &Settings, in_gesture: bool) {
        if self.gesture_recorded {
            return;
        }
        self.inner.record(previous.clone());
        self.gesture_recorded = in_gesture;
    }
    /// Called once per frame after commits; ends the gesture on release.
    pub fn end_frame(&mut self, pointer_down: bool) {
        if !pointer_down {
            self.gesture_recorded = false;
        }
    }
    pub fn can_undo(&self) -> bool {
        self.inner.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.inner.can_redo()
    }
    pub fn has_b(&self) -> bool {
        self.inner.has_b()
    }
    pub fn undo(
        &mut self,
        current: &Settings,
        spec: PrepareSpec,
    ) -> Result<Option<Settings>, String> {
        self.gesture_recorded = false;
        self.inner.undo(current, spec)
    }
    pub fn redo(
        &mut self,
        current: &Settings,
        spec: PrepareSpec,
    ) -> Result<Option<Settings>, String> {
        self.gesture_recorded = false;
        self.inner.redo(current, spec)
    }
    pub fn swap_ab(
        &mut self,
        current: &Settings,
        spec: PrepareSpec,
    ) -> Result<Option<Settings>, String> {
        self.inner.swap_ab(current, spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;

    #[test]
    fn one_entry_per_gesture() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let mut history = OperationHistory::default();
        let start = Settings::default();
        let mut current = start.clone();
        for step in 1..=5 {
            history.record(&current, true);
            current.mix = 30.0 + step as f32;
            history.end_frame(true);
        }
        history.end_frame(false);
        assert_eq!(history.undo(&current, spec).unwrap(), Some(start));
        assert!(!history.can_undo());
        // Separate released edits are separate entries.
        history.record(&current, false);
        history.end_frame(false);
        history.record(&current, false);
        history.undo(&current, spec).unwrap();
        assert!(history.can_undo());
    }
}
