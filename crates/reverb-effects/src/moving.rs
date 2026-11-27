//! Time-varying and nonlinear effects with explicit signal-class bounds.
use crate::time::{Fir, Ring};
use reverb_core::module::PrepareError;

pub(crate) struct Oscillator {
    phase: f32,
    initial_phase: f32,
    step: f32,
}
impl Oscillator {
    pub(crate) fn new(hz: f32, rate: f32) -> Result<Self, PrepareError> {
        if !hz.is_finite() || hz.abs() >= rate * 0.5 {
            return Err(PrepareError::InvalidParameter);
        }
        Ok(Self {
            phase: 0.0,
            initial_phase: 0.0,
            step: std::f32::consts::TAU * hz / rate,
        })
    }
    pub(crate) fn reset(&mut self) {
        self.phase = self.initial_phase;
    }
    pub(crate) fn tick(&mut self) -> (f32, f32) {
        let pair = self.phase.sin_cos();
        self.phase = (self.phase + self.step).rem_euclid(std::f32::consts::TAU);
        pair
    }
}

pub(crate) struct Phaser {
    states: Vec<f32>,
    osc: Oscillator,
    center: f32,
    depth: f32,
}
impl Phaser {
    pub(crate) fn new(
        stages: usize,
        center: f32,
        depth: f32,
        hz: f32,
        rate: f32,
    ) -> Result<Self, PrepareError> {
        if stages == 0
            || stages > 16
            || !center.is_finite()
            || !depth.is_finite()
            || depth < 0.0
            || center.abs() + depth >= 1.0
        {
            return Err(PrepareError::InvalidParameter);
        }
        Ok(Self {
            states: vec![0.0; stages],
            osc: Oscillator::new(hz, rate)?,
            center,
            depth,
        })
    }
    pub(crate) fn bytes(&self) -> usize {
        self.states.len() * 4
    }
    pub(crate) fn reset(&mut self) {
        self.states.fill(0.0);
        self.osc.reset();
    }
    pub(crate) fn tick(&mut self, mut x: f32) -> f32 {
        let a = self.center + self.depth * self.osc.tick().0;
        let b = (1.0 - a * a).sqrt();
        // Orthogonal two-port scattering: x²+z² = y²+next_z²,
        // also when a changes between samples.
        for z in &mut self.states {
            let y = a * x + b * *z;
            *z = b * x - a * *z;
            if z.is_subnormal() {
                *z = 0.0;
            }
            x = y;
        }
        x
    }
}

pub(crate) struct ModDelay {
    ring: Ring,
    osc: Oscillator,
    base: f32,
    depth: f32,
    pub(crate) bound: f32,
}
impl ModDelay {
    pub(crate) fn new(base: f32, depth: f32, hz: f32, rate: f32) -> Result<Self, PrepareError> {
        if !base.is_finite()
            || !depth.is_finite()
            || depth < 0.0
            || base - depth < 1.0
            || base + depth > rate
        {
            return Err(PrepareError::InvalidParameter);
        }
        let n = (base + depth).ceil() as usize + 1;
        // Each output is a convex combination of two past inputs. Each input
        // can occur in at most n output windows: Schur bound sqrt(n).
        let osc = Oscillator::new(hz, rate)?;
        // For slow monotone read positions, adjacent samples are separated
        // by at least m > 2/3. At most three tent weights overlap one input;
        // their sum is at most 3 - 2*m. Row sum is one (Schur test).
        // Include a conservative floating-point margin for phase/delay rounding.
        let drift = depth * (std::f32::consts::TAU * hz.abs() / rate + 2e-6)
            + (base + depth) * 4.0 * f32::EPSILON;
        let bound = if depth == 0.0 || hz == 0.0 {
            1.0 + 1e-6
        } else if drift < 0.3 {
            (1.0 + 2.0 * drift).sqrt() * (1.0 + 1e-5)
        } else {
            (n as f32).sqrt() * (1.0 + 1e-6)
        };
        Ok(Self {
            ring: Ring::new(n),
            osc,
            base,
            depth,
            bound,
        })
    }
    pub(crate) fn with_phase(mut self, phase: f32) -> Self {
        self.osc.initial_phase = phase.rem_euclid(std::f32::consts::TAU);
        self.osc.reset();
        self
    }
    pub(crate) fn bytes(&self) -> usize {
        self.ring.len() * 4
    }
    pub(crate) fn reset(&mut self) {
        self.ring.reset();
        self.osc.reset();
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let y = self
            .ring
            .fractional(self.base + self.depth * self.osc.tick().0);
        self.ring.push(x);
        y
    }
}

pub(crate) struct FrequencyShift {
    quadrature: Fir,
    dry: Ring,
    osc: Oscillator,
    pub(crate) bound: f32,
}
impl FrequencyShift {
    pub(crate) fn new(half: usize, hz: f32, rate: f32) -> Result<Self, PrepareError> {
        if !(2..=256).contains(&half) {
            return Err(PrepareError::InvalidParameter);
        }
        let taps = (0..=2 * half)
            .filter_map(|i| {
                let k = i as isize - half as isize;
                if k % 2 == 0 {
                    None
                } else {
                    let window = 0.5 + 0.5 * (std::f32::consts::PI * k as f32 / half as f32).cos();
                    Some((i, 2.0 * window / (std::f32::consts::PI * k as f32)))
                }
            })
            .collect();
        let quadrature = Fir::new(taps, rate)?;
        // At each sample, (cos, -sin) has unit norm. By Cauchy-Schwarz,
        // y² <= i² + q², even with time-varying phase. The delayed dry
        // branch has L2 norm one, and the FIR branch has its certified bound.
        let bound = 1.0_f32.hypot(quadrature.bound) * (1.0 + 1e-6);
        Ok(Self {
            quadrature,
            dry: Ring::new(half),
            osc: Oscillator::new(hz, rate)?,
            bound,
        })
    }
    pub(crate) fn latency(&self) -> usize {
        self.dry.len()
    }
    pub(crate) fn bytes(&self) -> usize {
        self.dry.len() * 4 + self.quadrature.bytes()
    }
    pub(crate) fn reset(&mut self) {
        self.dry.reset();
        self.quadrature.reset();
        self.osc.reset();
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let i = self.dry.ago(self.dry.len());
        self.dry.push(x);
        let q = self.quadrature.tick(x);
        let (s, c) = self.osc.tick();
        i * c - q * s
    }
}

pub(crate) struct Gate {
    threshold: f32,
    release: f32,
    envelope: f32,
}
impl Gate {
    pub(crate) fn new(threshold: f32, release: f32) -> Result<Self, PrepareError> {
        if !threshold.is_finite() || threshold < 0.0 || !(0.0..1.0).contains(&release) {
            return Err(PrepareError::InvalidParameter);
        }
        Ok(Self {
            threshold,
            release,
            envelope: 0.0,
        })
    }
    pub(crate) fn reset(&mut self) {
        self.envelope = 0.0;
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        self.envelope = (self.envelope * self.release).max(x.abs());
        if self.envelope.is_subnormal() {
            self.envelope = 0.0;
        }
        if self.envelope >= self.threshold {
            x
        } else {
            0.0
        }
    }
}
