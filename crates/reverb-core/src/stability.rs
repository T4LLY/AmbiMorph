//! Optional explicit safety envelope for the main delay state. It is not an
//! oscillation classifier and does not silently compress normal input.
use crate::freeze::energy;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    NonFinite,
    EnergyEnvelope,
}

#[derive(Debug, Default)]
pub(crate) struct Guard {
    pub(crate) fault: Option<Fault>,
    pub(crate) stored: f64,
    limit: Option<f64>,
}

impl Guard {
    pub(crate) fn set_limit(&mut self, limit: Option<f64>) -> bool {
        if limit.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            return false;
        }
        self.limit = limit;
        true
    }
    pub(crate) fn check(&mut self, read: &[f32], write: &[f32], output: &[f32]) -> bool {
        if !read
            .iter()
            .chain(write)
            .chain(output)
            .all(|v| v.is_finite())
        {
            self.fault = Some(Fault::NonFinite);
            return false;
        }
        self.stored = (self.stored - energy(read) + energy(write)).max(0.0);
        if self.limit.is_some_and(|limit| self.stored > limit) {
            self.fault = Some(Fault::EnergyEnvelope);
            return false;
        }
        true
    }
    pub(crate) fn reset(&mut self) {
        self.fault = None;
        self.stored = 0.0;
    }
}
