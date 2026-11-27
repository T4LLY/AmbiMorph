//! Shared FDN injection/output matrices. Explicit raw coefficients allow
//! independent editing; normalization never changes the stored configuration.
use crate::delay::{MAX_LINES, Random};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpatialConfig {
    pub input: [[f32; 2]; MAX_LINES],
    pub output: [[f32; 2]; MAX_LINES],
    pub width: f32,
}

impl SpatialConfig {
    /// Deterministic experimental stereo allocation, not a product preset.
    pub fn seeded(seed: u64, width: f32) -> Self {
        let mut rng = Random(seed);
        let input = std::array::from_fn(|i| if i % 2 == 0 { [1.0, 0.0] } else { [0.0, 1.0] });
        let output = std::array::from_fn(|i| {
            let sign = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            if i % 2 == 0 { [sign, 0.0] } else { [0.0, sign] }
        });
        Self {
            input,
            output,
            width,
        }
    }

    pub(crate) fn prepare(&self, n: usize) -> Option<Self> {
        if !(0.0..=2.0).contains(&self.width)
            || !self
                .input
                .iter()
                .chain(&self.output)
                .flatten()
                .all(|v| (-1.0..=1.0).contains(v))
        {
            return None;
        }
        let mut result = self.clone();
        for matrix in [&mut result.input, &mut result.output] {
            for ch in 0..2 {
                let norm = matrix[..n]
                    .iter()
                    .map(|v| v[ch] * v[ch])
                    .sum::<f32>()
                    .sqrt()
                    .max(1.0);
                for v in &mut matrix[..n] {
                    v[ch] /= norm;
                }
            }
        }
        Some(result)
    }

    pub(crate) fn inject(&self, i: usize, x: [f32; 2]) -> f32 {
        self.input[i][0] * x[0] + self.input[i][1] * x[1]
    }

    pub(crate) fn collect(&self, x: &[f32]) -> [f32; 2] {
        let mut out = [0.0; 2];
        for (&sample, gain) in x.iter().zip(&self.output) {
            out[0] += sample * gain[0];
            out[1] += sample * gain[1];
        }
        out
    }

    pub(crate) fn widen(&self, x: [f32; 2]) -> [f32; 2] {
        let mid = (x[0] + x[1]) * 0.5;
        let side = (x[0] - x[1]) * 0.5 * self.width;
        [mid + side, mid - side]
    }
}
