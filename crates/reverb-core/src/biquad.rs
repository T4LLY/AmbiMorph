//! Shared stable second-order sections for fixed spectral decay and wet EQ.
use crate::decay::{DecayPoint, Shape};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Coeff {
    pub(crate) b: [f64; 3],
    pub(crate) a: [f64; 3],
}

impl Coeff {
    pub(crate) fn new(p: DecayPoint, rate: f32, gain: f64) -> Option<Self> {
        let a = gain.sqrt();
        let w = std::f64::consts::TAU * f64::from(p.frequency / rate);
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * f64::from(p.q));
        let (b, d) = match p.shape {
            Shape::Bell => (
                [1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a],
                [1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a],
            ),
            Shape::LowShelf => {
                let t = 2.0 * a.sqrt() * alpha;
                (
                    [
                        a * ((a + 1.0) - (a - 1.0) * c + t),
                        2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                        a * ((a + 1.0) - (a - 1.0) * c - t),
                    ],
                    [
                        (a + 1.0) + (a - 1.0) * c + t,
                        -2.0 * ((a - 1.0) + (a + 1.0) * c),
                        (a + 1.0) + (a - 1.0) * c - t,
                    ],
                )
            }
            Shape::HighShelf => {
                let t = 2.0 * a.sqrt() * alpha;
                (
                    [
                        a * ((a + 1.0) + (a - 1.0) * c + t),
                        -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                        a * ((a + 1.0) + (a - 1.0) * c - t),
                    ],
                    [
                        (a + 1.0) - (a - 1.0) * c + t,
                        2.0 * ((a - 1.0) - (a + 1.0) * c),
                        (a + 1.0) - (a - 1.0) * c - t,
                    ],
                )
            }
        };
        Self::from_raw(b, d)
    }

    fn from_raw(b: [f64; 3], a: [f64; 3]) -> Option<Self> {
        if !a[0].is_finite() || a[0] == 0.0 {
            return None;
        }
        // Validate actual f32 coefficients used by runtime, not ideal f64.
        let result = Self {
            b: b.map(|v| f64::from((v / a[0]) as f32)),
            a: a.map(|v| f64::from((v / a[0]) as f32)),
        };
        if result.b.iter().chain(&result.a).all(|v| v.is_finite())
            && result.a[2].abs() < 1.0
            && 1.0 + result.a[1] + result.a[2] > 0.0
            && 1.0 - result.a[1] + result.a[2] > 0.0
        {
            Some(result)
        } else {
            None
        }
    }

    pub(crate) fn magnitude(self, x: f64) -> f64 {
        let magnitude = |v: [f64; 3]| {
            let re = v[1] + (v[0] + v[2]) * x;
            re * re + (v[0] - v[2]).powi(2) * (1.0 - x * x)
        };
        (magnitude(self.b) / magnitude(self.a)).sqrt()
    }

    /// Conservative bound for the entire frequency interval, not sampled bins.
    /// For |b(e^jw)|² and |a(e^jw)|², the extrema of each quadratic in cos(w)
    /// occur at endpoints or the vertex. Their ratio bounds every frequency.
    pub(crate) fn upper_bound(self) -> Option<f64> {
        fn extrema(v: [f64; 3]) -> (f64, f64) {
            let [a, b, c] = v;
            let q = 4.0 * a * c;
            let l = 2.0 * b * (a + c);
            let eval = |x: f64| (b + (a + c) * x).powi(2) + (a - c).powi(2) * (1.0 - x * x);
            let mut low = eval(-1.0).min(eval(1.0));
            let mut high = eval(-1.0).max(eval(1.0));
            if q != 0.0 {
                let x = -l / (2.0 * q);
                if (-1.0..=1.0).contains(&x) {
                    low = low.min(eval(x));
                    high = high.max(eval(x));
                }
            }
            (low, high)
        }
        // Tighten the bound by proving M² D(x)-N(x) >= 0 for every x.
        // Bisection starts from the independently bounded numerator/denominator.
        let (min_d, _) = extrema(self.a);
        let (_, max_n) = extrema(self.b);
        if min_d <= 0.0 || !max_n.is_finite() {
            return None;
        }
        let mut hi = (max_n / min_d).max(1.0);
        let mut lo = 0.0;
        let poly = |v: [f64; 3]| {
            [
                v[1] * v[1] + (v[0] - v[2]).powi(2),
                2.0 * v[1] * (v[0] + v[2]),
                4.0 * v[0] * v[2],
            ]
        };
        let d = poly(self.a);
        let n = poly(self.b);
        let certified = |m: f64| {
            let [c, b, a] = std::array::from_fn(|i| m * d[i] - n[i]);
            let eval = |x: f64| (a * x + b) * x + c;
            let mut min = eval(-1.0).min(eval(1.0));
            if a > 0.0 {
                min = min.min(eval((-b / (2.0 * a)).clamp(-1.0, 1.0)));
            }
            let margin = 64.0
                * f64::EPSILON
                * (m * d.iter().map(|v| v.abs()).sum::<f64>()
                    + n.iter().map(|v| v.abs()).sum::<f64>());
            min.is_finite() && min >= margin
        };
        // The starting ratio itself must also pass the rounding-margin test.
        // A finite frequency grid is not a substitute for this check.
        for _ in 0..48 {
            if certified(hi) {
                break;
            }
            hi *= 2.0;
        }
        if !certified(hi) {
            return None;
        }
        for _ in 0..64 {
            let m = (lo + hi) * 0.5;
            if certified(m) {
                hi = m;
            } else {
                lo = m;
            }
        }
        Some(hi.sqrt() * (1.0 + 1e-6))
    }
}

#[derive(Debug)]
pub(crate) struct Biquad {
    b: [f32; 3],
    a: [f32; 3],
    z: [f32; 2],
}
impl Biquad {
    pub(crate) fn new(c: Coeff) -> Self {
        Self {
            b: c.b.map(|v| v as f32),
            a: c.a.map(|v| v as f32),
            z: [0.0; 2],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.z = [0.0; 2];
    }

    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[1] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[2] * y;
        for state in &mut self.z {
            if state.is_subnormal() {
                *state = 0.0;
            }
        }
        y
    }
}

/// Stable, fixed linear section for feedback modules. All callers share the
/// same quantized coefficient validation, frequency-wide bound and DSP state.
#[derive(Debug)]
pub struct FixedBiquad {
    filter: Biquad,
    upper_bound: f32,
}

impl FixedBiquad {
    pub fn prepare(b: [f64; 3], a: [f64; 3]) -> Option<Self> {
        let coeff = Coeff::from_raw(b, a)?;
        let upper_bound = (coeff.upper_bound()? * (1.0 + 1e-6)) as f32;
        if !upper_bound.is_finite() {
            return None;
        }
        Some(Self {
            filter: Biquad::new(coeff),
            upper_bound,
        })
    }
    pub fn upper_bound(&self) -> f32 {
        self.upper_bound
    }
    pub fn reset(&mut self) {
        self.filter.reset();
    }
    pub fn process(&mut self, x: f32) -> f32 {
        self.filter.tick(x)
    }
}
