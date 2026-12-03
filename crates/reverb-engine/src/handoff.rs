//! Single-producer/single-consumer latest-value graph ownership handoff.
//! Allocate and drop endpoints on the control side, never in the callback.
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, Ordering};

struct Slot<T: Send>(AtomicPtr<T>);
impl<T: Send> Slot<T> {
    fn new() -> Self {
        Self(AtomicPtr::new(ptr::null_mut()))
    }
    fn exchange(&self, value: Option<Box<T>>) -> Option<Box<T>> {
        let next = value.map_or(ptr::null_mut(), Box::into_raw);
        let old = self.0.swap(next, Ordering::AcqRel);
        // SAFETY: every non-null pointer originated from Box::into_raw; atomic
        // exchange removes it from the slot and transfers unique ownership.
        if old.is_null() {
            None
        } else {
            Some(unsafe { Box::from_raw(old) })
        }
    }
    fn try_put(&self, value: Box<T>) -> Result<(), Box<T>> {
        let raw = Box::into_raw(value);
        if self
            .0
            .compare_exchange(ptr::null_mut(), raw, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            Ok(())
        } else {
            // SAFETY: the failed exchange did not publish raw. We still own it.
            Err(unsafe { Box::from_raw(raw) })
        }
    }
    fn empty(&self) -> bool {
        self.0.load(Ordering::Acquire).is_null()
    }
}
impl<T: Send> Drop for Slot<T> {
    fn drop(&mut self) {
        drop(self.exchange(None));
    }
}
struct Shared<T: Send> {
    pending: Slot<T>,
    retired: Slot<T>,
}
pub struct ControlHandoff<T: Send>(Arc<Shared<T>>);
pub struct AudioHandoff<T: Send>(Arc<Shared<T>>);

pub fn ownership_channel<T: Send>() -> (ControlHandoff<T>, AudioHandoff<T>) {
    let shared = Arc::new(Shared {
        pending: Slot::new(),
        retired: Slot::new(),
    });
    (ControlHandoff(Arc::clone(&shared)), AudioHandoff(shared))
}
impl<T: Send> ControlHandoff<T> {
    /// Replace pending work with the latest request; the superseded graph is
    /// reclaimed here, not in the audio callback.
    pub fn submit_latest(&mut self, next: Box<T>) {
        drop(self.0.pending.exchange(Some(next)));
    }
    /// Withdraw work only if audio has not taken ownership yet.
    pub fn cancel_pending(&mut self) -> Option<Box<T>> {
        self.0.pending.exchange(None)
    }
    pub fn reclaim(&mut self) -> Option<Box<T>> {
        self.0.retired.exchange(None)
    }
}
impl<T: Send> AudioHandoff<T> {
    pub fn take_latest(&mut self) -> Option<Box<T>> {
        self.0.pending.exchange(None)
    }
    pub fn retirement_available(&self) -> bool {
        self.0.retired.empty()
    }
    /// On full, the caller retains ownership; never discard the Err on audio.
    pub fn try_retire(&mut self, old: Box<T>) -> Result<(), Box<T>> {
        self.0.retired.try_put(old)
    }
}
