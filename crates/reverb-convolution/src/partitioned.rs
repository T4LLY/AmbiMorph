use crate::fft::{Complex, Plan};
use crate::{Frame, Matrix, PrepareError, PrepareLimits};
use std::mem::size_of;

/// Direct head followed by one or more FFT stages. Each stage starts at
/// its own block size in the IR, so its first output is due on the next
/// input block. No additional PDC, independent of host block boundaries.
pub struct Convolver {
    block: usize,
    len: usize,
    mono: bool,
    heads: [Vec<f32>; 4],
    input: Vec<Frame>,
    pos: usize,
    stages: Vec<Stage>,
    pending: usize,
    bytes: usize,
    padding: usize,
}

struct Stage {
    input: Vec<Frame>,
    pos: usize,
    tail: Tail,
}

struct Tail {
    plan: Plan,
    filters: [Vec<Complex>; 4],
    history: [Vec<Complex>; 2],
    work: Vec<Complex>,
    output: Vec<Frame>,
    overlap: Vec<Frame>,
    parts: usize,
    write: usize,
}

impl Convolver {
    pub fn prepare(
        matrix: Matrix<'_>,
        block: usize,
        limits: PrepareLimits,
    ) -> Result<Self, PrepareError> {
        Self::prepare_nonuniform(matrix, &[block], limits)
    }
    /// Increasing powers of two. A stage of size B covers [B, next_B),
    /// and the final stage covers the rest of the IR. No size defaults.
    pub fn prepare_nonuniform(
        matrix: Matrix<'_>,
        blocks: &[usize],
        limits: PrepareLimits,
    ) -> Result<Self, PrepareError> {
        let Some(&block) = blocks.first() else {
            return Err(PrepareError::InvalidPartition);
        };
        if blocks.iter().any(|&b| b < 2 || !b.is_power_of_two())
            || blocks.windows(2).any(|w| w[0] >= w[1])
        {
            return Err(PrepareError::InvalidPartition);
        }
        let paths = matrix.paths();
        let len = matrix.len();
        if len == 0 || paths.iter().any(|p| p.iter().any(|v| !v.is_finite())) {
            return Err(PrepareError::InvalidImpulse);
        }
        if len > limits.max_ir_frames {
            return Err(PrepareError::ResourceLimit);
        }
        let overflow = PrepareError::ResourceLimit;
        let largest = blocks
            .iter()
            .copied()
            .take_while(|&b| b < len)
            .last()
            .unwrap_or(block);
        let padding = largest.checked_mul(2).ok_or(overflow)?;
        len.checked_add(padding).ok_or(overflow)?;
        let mut bytes = block
            .checked_mul(4 * size_of::<f32>() + size_of::<Frame>())
            .ok_or(overflow)?;
        bytes = bytes
            .checked_add(
                blocks
                    .len()
                    .checked_mul(size_of::<Stage>())
                    .ok_or(overflow)?,
            )
            .ok_or(overflow)?;
        // Preflight all stage allocations before building plans.
        for (i, &b) in blocks.iter().enumerate().take_while(|&(_, b)| *b < len) {
            let end = blocks.get(i + 1).copied().unwrap_or(len).min(len);
            let parts = (end - b).div_ceil(b);
            let n = b.checked_mul(2).ok_or(overflow)?;
            let bins = parts.checked_mul(n).ok_or(overflow)?;
            let spectra = bins
                .checked_mul(6)
                .and_then(|v| v.checked_add(n))
                .and_then(|v| v.checked_add(n / 2))
                .and_then(|v| v.checked_mul(size_of::<Complex>()))
                .ok_or(overflow)?;
            // FFT bit reversal, input block, output and overlap.
            let other = n
                .checked_mul(size_of::<usize>())
                .and_then(|v| v.checked_add(b.checked_mul(3 * size_of::<Frame>())?))
                .ok_or(overflow)?;
            bytes = bytes
                .checked_add(spectra)
                .and_then(|v| v.checked_add(other))
                .ok_or(overflow)?;
        }
        if bytes > limits.max_buffer_bytes || bytes > isize::MAX as usize {
            return Err(overflow);
        }
        let heads = paths.map(|p| p[..p.len().min(block)].to_vec());
        let mut stages = Vec::with_capacity(blocks.len());
        for (i, &b) in blocks.iter().enumerate().take_while(|&(_, b)| *b < len) {
            let end = blocks.get(i + 1).copied().unwrap_or(len).min(len);
            let parts = (end - b).div_ceil(b);
            let truncated = paths.map(|p| &p[..p.len().min(end)]);
            stages.push(Stage {
                input: vec![[0.0; 2]; b],
                pos: 0,
                tail: Tail::new(truncated, b, parts),
            });
        }
        Ok(Self {
            block,
            len,
            mono: matrix.is_mono(),
            heads,
            input: vec![[0.0; 2]; block],
            pos: 0,
            stages,
            pending: 0,
            bytes,
            padding,
        })
    }
    /// Clear history but keep all plans, spectra and allocations intact.
    pub fn reset(&mut self) {
        self.input.fill([0.0; 2]);
        self.pos = 0;
        self.pending = 0;
        for stage in &mut self.stages {
            stage.input.fill([0.0; 2]);
            stage.pos = 0;
            for history in &mut stage.tail.history {
                history.fill(Complex::default());
            }
            stage.tail.work.fill(Complex::default());
            stage.tail.output.fill([0.0; 2]);
            stage.tail.overlap.fill([0.0; 2]);
            stage.tail.write = 0;
        }
    }

    pub fn latency_samples(&self) -> usize {
        0
    }
    pub fn ir_frames(&self) -> usize {
        self.len
    }
    pub fn is_mono(&self) -> bool {
        self.mono
    }
    pub fn buffer_bytes_upper_bound(&self) -> usize {
        self.bytes
    }
    /// Conservative: includes zero padding needed to clear FFT history.
    pub fn has_pending(&self) -> bool {
        self.pending != 0
    }
    pub fn process_frame(&mut self, mut input: Frame) -> Frame {
        for x in &mut input {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
        if self.mono {
            input[1] = 0.0;
        }
        if input != [0.0; 2] {
            self.pending = self.len + self.padding;
        } else if self.pending == 0 {
            return [0.0; 2];
        } else {
            self.pending -= 1;
        }
        self.input[self.pos] = input;
        let mut y = [0.0; 2];
        for stage in &mut self.stages {
            let wet = stage.process(input, self.mono);
            y[0] += wet[0];
            y[1] += wet[1];
        }
        for (p, h) in self.heads.iter().enumerate() {
            for (k, &tap) in h.iter().enumerate() {
                let idx = self.pos.wrapping_sub(k) & (self.block - 1);
                y[p / 2] += self.input[idx][p % 2] * tap;
            }
        }
        self.pos += 1;
        if self.pos == self.block {
            self.pos = 0;
        }
        y.map(|v| if v.is_finite() { v } else { 0.0 })
    }
    /// All frames are processed in place, regardless of host block boundaries.
    pub fn process(&mut self, frames: &mut [Frame]) {
        for frame in frames {
            *frame = self.process_frame(*frame);
        }
    }
}

impl Stage {
    fn process(&mut self, input: Frame, mono: bool) -> Frame {
        let output = self.tail.output[self.pos];
        self.input[self.pos] = input;
        self.pos += 1;
        if self.pos == self.input.len() {
            self.pos = 0;
            self.tail.finish_block(&self.input, mono);
        }
        output
    }
}

impl Tail {
    fn new(paths: [&[f32]; 4], block: usize, parts: usize) -> Self {
        let n = 2 * block;
        let plan = Plan::new(n);
        let filters = paths.map(|h| {
            if h.len() <= block {
                return Vec::new();
            }
            let mut result = vec![Complex::default(); (h.len() - block).div_ceil(block) * n];
            for (spectrum, taps) in result.chunks_exact_mut(n).zip(h[block..].chunks(block)) {
                for (bin, &tap) in spectrum.iter_mut().zip(taps) {
                    bin.re = tap;
                }
                plan.transform(spectrum, false);
            }
            result
        });
        Self {
            plan,
            filters,
            history: std::array::from_fn(|_| vec![Complex::default(); parts * n]),
            work: vec![Complex::default(); n],
            output: vec![[0.0; 2]; block],
            overlap: vec![[0.0; 2]; block],
            parts,
            write: 0,
        }
    }
    fn finish_block(&mut self, input: &[Frame], mono: bool) {
        let block = input.len();
        let n = block * 2;
        for (i, history) in self
            .history
            .iter_mut()
            .enumerate()
            .take(if mono { 1 } else { 2 })
        {
            let spectrum = &mut history[self.write * n..(self.write + 1) * n];
            spectrum.fill(Complex::default());
            for (bin, frame) in spectrum.iter_mut().zip(input) {
                bin.re = frame[i];
            }
            self.plan.transform(spectrum, false);
        }
        for (o, filters) in self.filters.chunks_exact(2).enumerate() {
            self.work.fill(Complex::default());
            for (filter, history) in filters.iter().zip(&self.history) {
                for (p, h) in filter.chunks_exact(n).enumerate() {
                    let read = (self.write + self.parts - p) % self.parts;
                    let x = &history[read * n..(read + 1) * n];
                    for ((sum, &a), &b) in self.work.iter_mut().zip(h).zip(x) {
                        sum.add_assign(a.mul(b));
                    }
                }
            }
            self.plan.transform(&mut self.work, true);
            for (k, (out, overlap)) in self.output.iter_mut().zip(&mut self.overlap).enumerate() {
                out[o] = self.work[k].re + overlap[o];
                overlap[o] = self.work[k + block].re;
            }
        }
        self.write = (self.write + 1) % self.parts;
    }
}
