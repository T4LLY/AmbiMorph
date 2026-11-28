//! Isolated high-cost experimental block transforms. No FFT or block storage
//! is present in the base engine. Block boundaries are intentionally explicit.
use reverb_core::module::PrepareError;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Transform {
    Reverse,
    Pitch(f32),
    Granular { ratio: f32, grain: usize },
    SpectralShift(i32),
    SpectralBlur(usize),
    Harmonic { fundamental: f32, amount: f32 },
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Complex {
    pub(crate) re: f32,
    pub(crate) im: f32,
}
impl Complex {
    pub(crate) fn scale(self, g: f32) -> Self {
        Self {
            re: self.re * g,
            im: self.im * g,
        }
    }
    fn add(self, b: Self) -> Self {
        Self {
            re: self.re + b.re,
            im: self.im + b.im,
        }
    }
    fn sub(self, b: Self) -> Self {
        Self {
            re: self.re - b.re,
            im: self.im - b.im,
        }
    }
    fn mul(self, b: Self) -> Self {
        Self {
            re: self.re * b.re - self.im * b.im,
            im: self.re * b.im + self.im * b.re,
        }
    }
    pub(crate) fn conj(self) -> Self {
        Self {
            re: self.re,
            im: -self.im,
        }
    }
}

pub(crate) struct Block {
    input: Vec<f32>,
    output: Vec<f32>,
    pos: usize,
    transform: Transform,
    spectrum: Vec<Complex>,
    scratch: Vec<Complex>,
    roots: Vec<Complex>,
    rate: f32,
    pub(crate) bound: f32,
}
impl Block {
    pub(crate) fn new(n: usize, transform: Transform, rate: f32) -> Result<Self, PrepareError> {
        if !(16..=4096).contains(&n) || !n.is_power_of_two() {
            return Err(PrepareError::InvalidParameter);
        }
        let valid_ratio = |r: f32| r.is_finite() && r > 0.0 && r <= 4.0;
        let bound = match transform {
            Transform::Reverse => 1.0,
            Transform::Pitch(r) if valid_ratio(r) => (n as f32).sqrt(),
            Transform::Granular { ratio, grain }
                if valid_ratio(ratio) && grain >= 2 && grain <= n =>
            {
                (n as f32).sqrt()
            }
            Transform::SpectralShift(b) if b.unsigned_abs() as usize <= n / 2 => 1.0,
            Transform::SpectralBlur(r) if r > 0 && r < n / 2 => 1.0,
            Transform::Harmonic {
                fundamental,
                amount,
            } if fundamental.is_finite()
                && fundamental >= rate / n as f32
                && fundamental < rate * 0.5
                && (0.0..=1.0).contains(&amount) =>
            {
                1.0
            }
            _ => return Err(PrepareError::InvalidParameter),
        };
        let spectral = matches!(
            transform,
            Transform::SpectralShift(_) | Transform::SpectralBlur(_) | Transform::Harmonic { .. }
        );
        let roots = if spectral {
            (0..n / 2)
                .map(|k| {
                    let (s, c) = (-std::f32::consts::TAU * k as f32 / n as f32).sin_cos();
                    Complex { re: c, im: s }
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            input: vec![0.0; n],
            output: vec![0.0; n],
            pos: 0,
            transform,
            spectrum: if spectral {
                vec![Complex::default(); n]
            } else {
                Vec::new()
            },
            scratch: if spectral {
                vec![Complex::default(); n]
            } else {
                Vec::new()
            },
            roots,
            rate,
            bound: bound * (1.0 + 1e-4),
        })
    }
    pub(crate) fn latency(&self) -> usize {
        self.input.len()
    }
    pub(crate) fn bytes(&self) -> usize {
        (self.input.len() + self.output.len()) * 4
            + (self.spectrum.len() + self.scratch.len() + self.roots.len())
                * std::mem::size_of::<Complex>()
    }
    pub(crate) fn reset(&mut self) {
        self.input.fill(0.0);
        self.output.fill(0.0);
        self.pos = 0;
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let y = self.output[self.pos];
        self.input[self.pos] = x;
        self.pos += 1;
        if self.pos == self.input.len() {
            self.render();
            self.pos = 0;
        }
        y
    }
    fn render(&mut self) {
        let n = self.input.len();
        match self.transform {
            Transform::Reverse => {
                for (y, x) in self.output.iter_mut().zip(self.input.iter().rev()) {
                    *y = *x;
                }
            }
            Transform::Pitch(ratio) => {
                if ratio == 1.0 {
                    self.output.copy_from_slice(&self.input);
                } else {
                    for (i, y) in self.output.iter_mut().enumerate() {
                        let p = (i as f32 * ratio).rem_euclid(n as f32);
                        let w = (std::f32::consts::PI * p / n as f32).sin().powi(2);
                        let other = (p + n as f32 * 0.5).rem_euclid(n as f32);
                        *y = w * interpolate(&self.input, p)
                            + (1.0 - w) * interpolate(&self.input, other);
                    }
                }
            }
            Transform::Granular { ratio, grain } => {
                let hop = grain / 2;
                for (i, y) in self.output.iter_mut().enumerate() {
                    let start = i / hop * hop;
                    let local = i - start;
                    let w = (std::f32::consts::FRAC_PI_2 * local as f32 / hop as f32)
                        .sin()
                        .powi(2);
                    let current = start as f32 + local as f32 * ratio;
                    let previous = start as f32 - hop as f32 + (local + hop) as f32 * ratio;
                    *y = w * interpolate(&self.input, current.rem_euclid(n as f32))
                        + (1.0 - w) * interpolate(&self.input, previous.rem_euclid(n as f32));
                }
            }
            _ => self.spectral(),
        }
        for y in &mut self.output {
            if y.is_subnormal() {
                *y = 0.0;
            }
        }
        debug_assert_eq!(self.output.len(), n);
    }
    fn spectral(&mut self) {
        let n = self.input.len();
        for (z, &x) in self.spectrum.iter_mut().zip(&self.input) {
            *z = Complex { re: x, im: 0.0 };
        }
        fft(&mut self.spectrum, &self.roots, false);
        self.scratch.fill(Complex::default());
        // Only positive interior bins are transformed. Mirror them for real
        // output; DC/Nyquist pass unchanged. This avoids doubling their weight.
        self.scratch[0] = Complex {
            re: self.spectrum[0].re,
            im: 0.0,
        };
        self.scratch[n / 2] = Complex {
            re: self.spectrum[n / 2].re,
            im: 0.0,
        };
        for k in 1..n / 2 {
            let z = match self.transform {
                Transform::SpectralShift(shift) => {
                    let src = k as i64 - i64::from(shift);
                    if src > 0 && src < (n / 2) as i64 {
                        self.spectrum[src as usize]
                    } else {
                        Complex::default()
                    }
                }
                Transform::SpectralBlur(radius) => {
                    let low = k.saturating_sub(radius).max(1);
                    let high = (k + radius).min(n / 2 - 1);
                    self.spectrum[low..=high]
                        .iter()
                        .fold(Complex::default(), |a, &b| a.add(b))
                        .scale(1.0 / (2 * radius + 1) as f32)
                }
                Transform::Harmonic {
                    fundamental,
                    amount,
                } => {
                    let harmonic = k as f32 * self.rate / n as f32 / fundamental;
                    let d = (harmonic - harmonic.round()).abs();
                    self.spectrum[k].scale(1.0 - amount * (2.0 * d).min(1.0))
                }
                _ => unreachable!(),
            };
            self.scratch[k] = z;
            self.scratch[n - k] = z.conj();
        }
        fft(&mut self.scratch, &self.roots, true);
        for (y, z) in self.output.iter_mut().zip(&self.scratch) {
            *y = z.re;
        }
    }
}
fn interpolate(input: &[f32], p: f32) -> f32 {
    let i = p.floor() as usize;
    let t = p - i as f32;
    input.get(i).copied().unwrap_or(0.0) * (1.0 - t) + input.get(i + 1).copied().unwrap_or(0.0) * t
}
pub(crate) fn fft(values: &mut [Complex], roots: &[Complex], inverse: bool) {
    let n = values.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if j > i {
            values.swap(i, j);
        }
    }
    let mut width = 2;
    while width <= n {
        let half = width / 2;
        let stride = n / width;
        for group in values.chunks_exact_mut(width) {
            let (lo, hi) = group.split_at_mut(half);
            for ((a, b), &root) in lo.iter_mut().zip(hi).zip(roots.iter().step_by(stride)) {
                let w = if inverse { root.conj() } else { root };
                let product = b.mul(w);
                let original = *a;
                *a = original.add(product);
                *b = original.sub(product);
            }
        }
        width *= 2;
    }
    if inverse {
        for z in values {
            *z = z.scale(1.0 / n as f32);
        }
    }
}

#[cfg(test)]
mod fft_tests {
    use super::*;

    #[test]
    fn split_butterflies_round_trip() {
        for n in [256, 1024, 4096] {
            let roots = (0..n / 2)
                .map(|i| {
                    let (im, re) = (-std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
                    Complex { re, im }
                })
                .collect::<Vec<_>>();
            let original = (0..n)
                .map(|i| Complex {
                    re: (i as f32 * 0.131).sin(),
                    im: (i as f32 * 0.273).cos(),
                })
                .collect::<Vec<_>>();
            let mut data = original.clone();
            fft(&mut data, &roots, false);
            fft(&mut data, &roots, true);
            for (actual, expected) in data.iter().zip(original) {
                assert!((actual.re - expected.re).abs() < 2e-5);
                assert!((actual.im - expected.im).abs() < 2e-5);
            }
        }
    }
}
