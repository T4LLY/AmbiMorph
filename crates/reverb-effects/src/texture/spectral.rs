//! Windowed overlap-add spectral magnitude diffusion with separate phase.
use super::{count, finite, info, range};
use crate::block::{Complex, fft};
use reverb_core::module::{PrepareError, PreparedInfo, PreparedModule};

struct Mist {
    input: Vec<f32>,
    output: Vec<f32>,
    window: Vec<f32>,
    frame: Vec<Complex>,
    roots: Vec<Complex>,
    prefix: Vec<f32>,
    memory: Vec<f32>,
    phase: Vec<Complex>,
    pos: usize,
    until: usize,
    radius: usize,
    persistence: f32,
    info: PreparedInfo,
}
pub(super) fn prepare(
    n: usize,
    radius: usize,
    persistence: f32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    if !n.is_power_of_two() {
        return Err(PrepareError::InvalidParameter);
    }
    let n = count(n, 256, 4096)?;
    let radius = count(radius, 1, 32)?;
    let persistence = range(persistence, 0.0, 0.98)?;
    let window = (0..n)
        .map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / n as f32).sin())
        .collect();
    let roots = (0..n / 2)
        .map(|i| {
            let (im, re) = (-std::f32::consts::TAU * i as f32 / n as f32).sin_cos();
            Complex { re, im }
        })
        .collect();
    let bytes = (4 * n + 4) * 4
        + (2 * n + 1) * std::mem::size_of::<Complex>()
        + std::mem::size_of::<Mist>();
    Ok(Box::new(Mist {
        input: vec![0.0; n],
        output: vec![0.0; n],
        window,
        frame: vec![Complex::default(); n],
        roots,
        prefix: vec![0.0; n / 2 + 2],
        memory: vec![0.0; n / 2 + 1],
        phase: vec![Complex { re: 1.0, im: 0.0 }; n / 2 + 1],
        pos: 0,
        until: n / 2,
        radius,
        persistence,
        info: info(bytes, n),
    }))
}
impl Mist {
    fn render(&mut self) {
        let n = self.input.len();
        for i in 0..n {
            self.frame[i] = Complex {
                re: self.input[(self.pos + i) % n] * self.window[i],
                im: 0.0,
            };
        }
        fft(&mut self.frame, &self.roots, false);
        self.prefix[0] = 0.0;
        for k in 0..=n / 2 {
            let z = self.frame[k];
            let mag = z.re.hypot(z.im);
            self.prefix[k + 1] = self.prefix[k] + mag;
            if mag > 1e-12 {
                self.phase[k] = z.scale(1.0 / mag);
            } else if k % 2 != 0 {
                self.phase[k] = self.phase[k].scale(-1.0);
            }
        }
        for k in 0..=n / 2 {
            let lo = k.saturating_sub(self.radius);
            let hi = (k + self.radius).min(n / 2);
            let mag = (self.prefix[hi + 1] - self.prefix[lo]) / (hi - lo + 1) as f32;
            self.memory[k] =
                finite(self.memory[k] * self.persistence + mag * (1.0 - self.persistence));
            let mut z = self.phase[k].scale(self.memory[k]);
            if k == 0 || k == n / 2 {
                z.im = 0.0;
            }
            self.frame[k] = z;
            if k > 0 && k < n / 2 {
                self.frame[n - k] = z.conj();
            }
        }
        fft(&mut self.frame, &self.roots, true);
        for i in 0..n {
            let at = (self.pos + i) % n;
            self.output[at] = finite(self.output[at] + self.frame[i].re * self.window[i]);
        }
    }
}
impl PreparedModule for Mist {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        self.input.fill(0.0);
        self.output.fill(0.0);
        self.memory.fill(0.0);
        self.phase.fill(Complex { re: 1.0, im: 0.0 });
        self.pos = 0;
        self.until = self.input.len() / 2;
    }
    fn process(&mut self, x: f32) -> f32 {
        let y = self.output[self.pos];
        self.output[self.pos] = 0.0;
        self.input[self.pos] = finite(x);
        self.pos = (self.pos + 1) % self.input.len();
        self.until -= 1;
        if self.until == 0 {
            self.render();
            self.until = self.input.len() / 2;
        }
        y
    }
}
