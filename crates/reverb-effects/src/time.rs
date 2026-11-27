//! Delay/all-pass/FIR primitives; all storage is allocated in prepare.
use reverb_core::module::PrepareError;

pub(crate) struct Ring {
    data: Vec<f32>,
    pos: usize,
}
impl Ring {
    pub(crate) fn new(n: usize) -> Self {
        Self {
            data: vec![0.0; n],
            pos: 0,
        }
    }
    pub(crate) fn len(&self) -> usize {
        self.data.len()
    }
    pub(crate) fn reset(&mut self) {
        self.data.fill(0.0);
        self.pos = 0;
    }
    pub(crate) fn push(&mut self, x: f32) {
        self.data[self.pos] = if x.is_subnormal() { 0.0 } else { x };
        self.pos += 1;
        if self.pos == self.len() {
            self.pos = 0;
        }
    }
    pub(crate) fn ago(&self, delay: usize) -> f32 {
        self.data[(self.pos + self.len() - delay) % self.len()]
    }
    pub(crate) fn fractional(&self, delay: f32) -> f32 {
        let d = delay.floor() as usize;
        let t = delay - d as f32;
        self.ago(d) * (1.0 - t) + self.ago(d + 1) * t
    }
}

pub(crate) struct AllPass {
    ring: Ring,
    a: f32,
}
impl AllPass {
    pub(crate) fn new(n: usize, a: f32, rate: f32) -> Result<Self, PrepareError> {
        if n == 0 || n > rate as usize || !a.is_finite() || a.abs() >= 1.0 {
            return Err(PrepareError::InvalidParameter);
        }
        Ok(Self {
            ring: Ring::new(n),
            a,
        })
    }
    pub(crate) fn bytes(&self) -> usize {
        self.ring.len() * 4
    }
    pub(crate) fn reset(&mut self) {
        self.ring.reset();
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let d = self.ring.ago(self.ring.len());
        let v = x + self.a * d;
        self.ring.push(v);
        d - self.a * v
    }
}

pub(crate) struct Fir {
    ring: Ring,
    taps: Vec<(usize, f32)>,
    pub(crate) bound: f32,
}
impl Fir {
    pub(crate) fn new(taps: Vec<(usize, f32)>, rate: f32) -> Result<Self, PrepareError> {
        let n = taps
            .iter()
            .map(|t| t.0)
            .max()
            .ok_or(PrepareError::InvalidParameter)?;
        if n > rate as usize || !taps.iter().all(|t| t.1.is_finite()) {
            return Err(PrepareError::InvalidParameter);
        }
        let bound = taps.iter().map(|t| f64::from(t.1.abs())).sum::<f64>();
        let bound = (bound * (1.0 + 1e-6)) as f32;
        if !bound.is_finite() {
            return Err(PrepareError::UnverifiedSafety);
        }
        Ok(Self {
            ring: Ring::new(n.max(1)),
            taps,
            bound,
        })
    }
    pub(crate) fn bytes(&self) -> usize {
        self.ring.len() * 4 + self.taps.capacity() * std::mem::size_of::<(usize, f32)>()
    }
    pub(crate) fn reset(&mut self) {
        self.ring.reset();
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        let y = self
            .taps
            .iter()
            .map(|&(d, g)| g * if d == 0 { x } else { self.ring.ago(d) })
            .sum();
        self.ring.push(x);
        y
    }
}
