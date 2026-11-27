//! Prepared radix-2 FFT. No planning or allocation in transform().
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub(crate) struct Complex {
    pub re: f32,
    pub im: f32,
}
impl Complex {
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
    pub fn add_assign(&mut self, rhs: Self) {
        self.re += rhs.re;
        self.im += rhs.im;
    }
}

pub(crate) struct Plan {
    reverse: Vec<usize>,
    roots: Vec<Complex>,
}
impl Plan {
    pub fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two() && n >= 2);
        let bits = n.trailing_zeros();
        let reverse = (0..n)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();
        let roots = (0..n / 2)
            .map(|i| {
                let (im, re) = (-TAU * i as f32 / n as f32).sin_cos();
                Complex { re, im }
            })
            .collect();
        Self { reverse, roots }
    }
    pub fn transform(&self, values: &mut [Complex], inverse: bool) {
        let n = values.len();
        for (i, &j) in self.reverse.iter().enumerate() {
            if i < j {
                values.swap(i, j);
            }
        }
        let mut width = 2;
        loop {
            let half = width / 2;
            for chunk in values.chunks_exact_mut(width) {
                let (left, right) = chunk.split_at_mut(half);
                for (j, (a, b)) in left.iter_mut().zip(right).enumerate() {
                    let mut w = self.roots[j * (n / width)];
                    if inverse {
                        w.im = -w.im;
                    }
                    let u = *a;
                    let v = b.mul(w);
                    *a = Complex {
                        re: u.re + v.re,
                        im: u.im + v.im,
                    };
                    *b = Complex {
                        re: u.re - v.re,
                        im: u.im - v.im,
                    };
                }
            }
            if width == n {
                break;
            }
            width *= 2;
        }
        if inverse {
            let scale = 1.0 / n as f32;
            for value in values {
                value.re *= scale;
                value.im *= scale;
            }
        }
    }
}
