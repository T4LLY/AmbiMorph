//! Fixed-capacity SPSC channel for copy-only control tokens.
//! Construct and destroy endpoints outside the audio callback. Graph ownership
//! transfer/reclamation is a separate Phase 3 responsibility.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

struct Ring<const N: usize> {
    values: [AtomicU64; N],
    read: AtomicUsize,
    write: AtomicUsize,
}

pub struct ControlSender<const N: usize>(Arc<Ring<N>>);
pub struct AudioReceiver<const N: usize>(Arc<Ring<N>>);

pub fn control_channel<const N: usize>() -> (ControlSender<N>, AudioReceiver<N>) {
    // One reserved slot distinguishes empty and full; construction is not RT.
    assert!(N >= 2);
    let ring = Arc::new(Ring {
        values: std::array::from_fn(|_| AtomicU64::new(0)),
        read: AtomicUsize::new(0),
        write: AtomicUsize::new(0),
    });
    (ControlSender(Arc::clone(&ring)), AudioReceiver(ring))
}

impl<const N: usize> ControlSender<N> {
    /// On full, caller retains the token and can coalesce/retry on control thread.
    pub fn try_send(&mut self, token: u64) -> Result<(), u64> {
        let ring = &self.0;
        let write = ring.write.load(Ordering::Relaxed);
        let next = (write + 1) % N;
        if next == ring.read.load(Ordering::Acquire) {
            return Err(token);
        }
        ring.values[write].store(token, Ordering::Relaxed);
        ring.write.store(next, Ordering::Release);
        Ok(())
    }
}

impl<const N: usize> AudioReceiver<N> {
    pub fn try_receive(&mut self) -> Option<u64> {
        let ring = &self.0;
        let read = ring.read.load(Ordering::Relaxed);
        if read == ring.write.load(Ordering::Acquire) {
            return None;
        }
        let token = ring.values[read].load(Ordering::Relaxed);
        ring.read.store((read + 1) % N, Ordering::Release);
        Some(token)
    }

    /// Bounded draining, even if the producer continues writing concurrently.
    pub fn receive_latest(&mut self) -> Option<u64> {
        let mut latest = None;
        for _ in 0..(N - 1) {
            match self.try_receive() {
                Some(token) => latest = Some(token),
                None => break,
            }
        }
        latest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_full_empty_wrap_and_latest() {
        let (mut tx, mut rx) = control_channel::<3>();
        assert_eq!(rx.try_receive(), None);
        assert_eq!(tx.try_send(1), Ok(()));
        assert_eq!(tx.try_send(2), Ok(()));
        assert_eq!(tx.try_send(3), Err(3));
        assert_eq!(rx.try_receive(), Some(1));
        assert_eq!(tx.try_send(3), Ok(()));
        assert_eq!(rx.receive_latest(), Some(3));
        assert_eq!(rx.try_receive(), None);
    }

    #[test]
    fn concurrent_fifo_preserves_tokens() {
        let (mut tx, mut rx) = control_channel::<17>();
        let writer = std::thread::spawn(move || {
            for value in 0..10_000 {
                while tx.try_send(value).is_err() {
                    std::thread::yield_now();
                }
            }
        });
        for expected in 0..10_000 {
            loop {
                if let Some(value) = rx.try_receive() {
                    assert_eq!(value, expected);
                    break;
                }
                std::thread::yield_now();
            }
        }
        writer.join().unwrap();
    }
}
