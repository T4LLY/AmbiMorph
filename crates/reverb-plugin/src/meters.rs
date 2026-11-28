//! Fixed-memory, post-bypass peak telemetry. No allocation or locking.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

#[derive(Default)]
pub(crate) struct Meters {
    levels: [AtomicU32; 4],
}

impl Meters {
    pub fn reset(&self) {
        for value in &self.levels {
            value.store(0, Relaxed);
        }
    }

    pub fn record(&self, peaks: [f32; 4], frames: usize, rate: f32) {
        if frames == 0 || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        // 20 dB/second release; a new peak is visible across GUI polls.
        let release = 10.0_f32.powf(-(frames as f32) / rate);
        for (value, peak) in self.levels.iter().zip(peaks) {
            let previous = f32::from_bits(value.load(Relaxed));
            let level = peak.max(previous * release);
            value.store(if level < 1e-6 { 0 } else { level.to_bits() }, Relaxed);
        }
    }

    pub fn read(&self) -> [f32; 4] {
        std::array::from_fn(|i| f32::from_bits(self.levels[i].load(Relaxed)))
    }
}

pub(crate) fn peak_pair(peaks: &mut [f32], samples: [f32; 2]) {
    for (peak, sample) in peaks.iter_mut().zip(samples) {
        if sample.is_finite() {
            *peak = peak.max(sample.abs());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_release_independently_and_reset() {
        let meters = Meters::default();
        let mut peaks = [0.0; 4];
        peak_pair(&mut peaks[..2], [-2.0, f32::NAN]);
        peak_pair(&mut peaks[2..], [0.25, -0.5]);
        meters.record(peaks, 128, 48_000.0);
        assert_eq!(meters.read(), [2.0, 0.0, 0.25, 0.5]);
        meters.record([0.0; 4], 48_000, 48_000.0);
        assert!((meters.read()[0] - 0.2).abs() < 1e-6);
        meters.reset();
        assert_eq!(meters.read(), [0.0; 4]);
    }
}
