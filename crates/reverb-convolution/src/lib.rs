//! Candidate zero-extra-latency partitioned FIR, independent of the FDN.
mod fft;
mod partitioned;
pub use partitioned::Convolver;

pub type Frame = [f32; 2];
/// Transfer order is output/input: LL, LR, RL, RR. Empty paths are silent.
#[derive(Clone, Copy)]
pub struct Matrix<'a> {
    paths: [&'a [f32]; 4],
    mono: bool,
}
impl<'a> Matrix<'a> {
    pub fn mono_to_stereo(left: &'a [f32], right: &'a [f32]) -> Self {
        Self {
            paths: [left, &[], right, &[]],
            mono: true,
        }
    }
    pub fn stereo(left: &'a [f32], right: &'a [f32]) -> Self {
        Self {
            paths: [left, &[], &[], right],
            mono: false,
        }
    }
    pub fn true_stereo(ll: &'a [f32], lr: &'a [f32], rl: &'a [f32], rr: &'a [f32]) -> Self {
        Self {
            paths: [ll, lr, rl, rr],
            mono: false,
        }
    }
    pub fn paths(self) -> [&'a [f32]; 4] {
        self.paths
    }
    pub fn is_mono(self) -> bool {
        self.mono
    }
    pub fn len(self) -> usize {
        self.paths.iter().map(|p| p.len()).max().unwrap_or(0)
    }
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrepareLimits {
    pub max_ir_frames: usize,
    /// Maximum dynamic DSP buffer bytes, not allocator overhead.
    pub max_buffer_bytes: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareError {
    InvalidPartition,
    InvalidImpulse,
    ResourceLimit,
}

/// Slow reference for offline comparison; includes the entire finite tail.
pub fn direct_reference(matrix: Matrix<'_>, input: &[Frame]) -> Vec<Frame> {
    if matrix.is_empty() || input.is_empty() {
        return Vec::new();
    }
    let mut output = vec![[0.0; 2]; input.len() + matrix.len() - 1];
    for (path, h) in matrix.paths().iter().enumerate() {
        let o = path / 2;
        let i = path % 2;
        for (n, x) in input.iter().enumerate() {
            for (k, &tap) in h.iter().enumerate() {
                output[n + k][o] += x[i] * tap;
            }
        }
    }
    output
}
