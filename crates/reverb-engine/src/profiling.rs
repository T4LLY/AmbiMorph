//! Optional fixed-memory block profiler. Snapshot/percentile sorting happens
//! outside processing; measurements never change the quality configuration.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default)]
pub struct LoadSummary {
    pub blocks: usize,
    pub mean: f64,
    pub peak: f64,
    pub p99: f64,
    pub overloads: u64,
}

#[derive(Debug)]
pub struct BlockProfiler<const N: usize> {
    loads: [f64; N],
    next: usize,
    filled: usize,
    overloads: u64,
    enabled: bool,
}
impl<const N: usize> Default for BlockProfiler<N> {
    fn default() -> Self {
        Self {
            loads: [0.0; N],
            next: 0,
            filled: 0,
            overloads: 0,
            enabled: false,
        }
    }
}
impl<const N: usize> BlockProfiler<N> {
    pub fn enable(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    pub fn begin(&self) -> Option<Instant> {
        self.enabled.then(Instant::now)
    }
    pub fn end(&mut self, start: Option<Instant>, frames: usize, rate: f32) {
        if let Some(start) = start {
            self.record(start.elapsed(), frames, rate);
        }
    }
    pub fn record(&mut self, elapsed: Duration, frames: usize, rate: f32) {
        if !self.enabled || N == 0 || frames == 0 || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let load = elapsed.as_secs_f64() * f64::from(rate) / frames as f64;
        self.loads[self.next] = load;
        self.next = (self.next + 1) % N;
        self.filled = (self.filled + 1).min(N);
        if load > 1.0 {
            self.overloads = self.overloads.saturating_add(1);
        }
    }
    /// Control-side/offline only. Caller must obtain exclusive access or a
    /// separately transferred snapshot, never lock the audio thread to read it.
    pub fn summary(&self) -> LoadSummary {
        if self.filled == 0 {
            return LoadSummary::default();
        }
        let mut values = self.loads[..self.filled].to_vec();
        values.sort_by(f64::total_cmp);
        let rank = (99 * self.filled).div_ceil(100) - 1;
        LoadSummary {
            blocks: self.filled,
            mean: values.iter().sum::<f64>() / self.filled as f64,
            peak: values[self.filled - 1],
            p99: values[rank],
            overloads: self.overloads,
        }
    }
}
