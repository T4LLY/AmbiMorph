//! Runtime SIMD selection. The sum order is identical to the scalar path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MixKernel {
    Scalar,
    Simd,
}

impl MixKernel {
    pub fn detect() -> Self {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if std::arch::is_x86_feature_detected!("avx") {
            return Self::Simd;
        }
        Self::Scalar
    }

    pub(crate) fn mix(self, x: &mut [f32]) {
        let correction = 2.0 * x.iter().sum::<f32>() / x.len() as f32;
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if self == Self::Simd && x.len() >= 8 {
            // SAFETY: the private engine only selects Simd after runtime AVX
            // detection. This method is not public and operates on valid slices.
            unsafe {
                subtract_avx(x, correction);
            }
            return;
        }
        for value in x {
            *value -= correction;
        }
    }
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx")]
unsafe fn subtract_avx(x: &mut [f32], correction: f32) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;
    let c = _mm256_set1_ps(correction);
    let mut chunks = x.chunks_exact_mut(8);
    for chunk in &mut chunks {
        // SAFETY: each chunk contains 8 initialized contiguous f32 elements;
        // loadu/storeu have no alignment requirement.
        unsafe {
            let v = _mm256_loadu_ps(chunk.as_ptr());
            _mm256_storeu_ps(chunk.as_mut_ptr(), _mm256_sub_ps(v, c));
        }
    }
    for v in chunks.into_remainder() {
        *v -= correction;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_kernel_matches_scalar() {
        for n in [4, 8, 16] {
            let mut a: Vec<f32> = (0..n).map(|i| (i as f32 * 0.321).sin()).collect();
            let mut b = a.clone();
            MixKernel::Scalar.mix(&mut a);
            MixKernel::detect().mix(&mut b);
            assert_eq!(a, b);
        }
    }
}
