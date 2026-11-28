//! Offline-only profiler. Store every block, including the final partial block.
use reverb_engine::profiling::LoadSummary;
use std::time::{Duration, Instant};

pub(super) struct FullLoad {
    values: Vec<f64>,
    rate: f64,
}

impl FullLoad {
    pub(super) fn new(blocks: usize, rate: u32) -> Self {
        Self {
            values: Vec::with_capacity(blocks),
            rate: f64::from(rate),
        }
    }

    pub(super) fn end(&mut self, start: Instant, frames: usize) {
        self.record(start.elapsed(), frames);
    }

    fn record(&mut self, duration: Duration, frames: usize) {
        self.values
            .push(duration.as_secs_f64() * self.rate / frames as f64);
    }

    pub(super) fn summary(mut self) -> LoadSummary {
        if self.values.is_empty() {
            return LoadSummary::default();
        }
        self.values.sort_by(f64::total_cmp);
        let blocks = self.values.len();
        LoadSummary {
            blocks,
            mean: self.values.iter().sum::<f64>() / blocks as f64,
            peak: self.values[blocks - 1],
            p99: self.values[(99 * blocks).div_ceil(100) - 1],
            overloads: self.values.iter().filter(|&&load| load > 1.0).count() as u64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_run_keeps_early_peak_and_all_blocks() {
        let mut load = FullLoad::new(10_000, 48_000);
        load.record(Duration::from_millis(4), 128);
        for _ in 1..10_000 {
            load.record(Duration::from_micros(100), 128);
        }
        let result = load.summary();
        assert_eq!(result.blocks, 10_000);
        assert_eq!(result.overloads, 1);
        assert!((result.peak - 1.5).abs() < 1e-12);
        assert!((result.p99 - 0.0375).abs() < 1e-12);
    }
}
