use crate::IrError;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfflineError {
    Asset(IrError),
    InvalidParameter,
    Incompatible,
    Cancelled,
    ResourceLimit,
    Unmeasurable,
}

impl From<IrError> for OfflineError {
    fn from(value: IrError) -> Self {
        Self::Asset(value)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_frames: usize,
    pub max_work: u64,
}

/// One control object per offline job. A different thread may cancel it or
/// read progress (work units, not a percentage of unknown total work).
#[derive(Debug, Default)]
pub struct JobControl {
    cancelled: AtomicBool,
    completed: AtomicU64,
}

impl JobControl {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn completed(&self) -> u64 {
        self.completed.load(Ordering::Relaxed)
    }
}

pub struct Job<'a> {
    limits: Limits,
    control: &'a JobControl,
    completed: u64,
}

impl<'a> Job<'a> {
    pub fn new(limits: Limits, control: &'a JobControl) -> Self {
        Self {
            limits,
            control,
            completed: 0,
        }
    }

    pub fn max_frames(&self) -> usize {
        self.limits.max_frames
    }

    pub fn frames(&mut self, frames: usize, channels: usize) -> Result<(), OfflineError> {
        if frames == 0 || !matches!(channels, 1 | 2 | 4) {
            return Err(OfflineError::InvalidParameter);
        }
        if frames > self.limits.max_frames
            || frames
                .checked_mul(channels)
                .is_none_or(|n| n > isize::MAX as usize / 8)
        {
            return Err(OfflineError::ResourceLimit);
        }
        self.step((frames * channels) as u64)
    }

    pub fn step(&mut self, work: u64) -> Result<(), OfflineError> {
        if self.control.is_cancelled() {
            return Err(OfflineError::Cancelled);
        }
        self.completed = self
            .completed
            .checked_add(work)
            .ok_or(OfflineError::ResourceLimit)?;
        if self.completed > self.limits.max_work {
            return Err(OfflineError::ResourceLimit);
        }
        self.control
            .completed
            .store(self.completed, Ordering::Relaxed);
        Ok(())
    }
}

pub(crate) fn finite(value: f64) -> Result<f32, OfflineError> {
    let value = value as f32;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(OfflineError::Asset(IrError::NonFinite))
    }
}
