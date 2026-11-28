//! Windowed overlap-add spectral power redistribution with separate phase.
use super::{count, finite, info, range};
use crate::block::{Complex, fft};
use reverb_core::module::{PrepareError, PreparedInfo, PreparedModule};

struct Mist {
    input: Vec<f32>,
    output: Vec<f32>,
    window: Vec<f32>,
    frame: Vec<Complex>,
    roots: Vec<Complex>,
    prefix: Vec<f64>,
    memory: Vec<f32>,
    phase: Vec<Complex>,
    pos: usize,
    until: usize,
    initial_until: usize,
    radius: usize,
    persistence: f32,
    info: PreparedInfo,
}
pub(super) fn prepare(
    n: usize,
    radius: usize,
    persistence: f32,
    channel: u32,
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
    let bytes = (3 * n + n / 2 + 1) * std::mem::size_of::<f32>()
        + (n / 2 + 2) * std::mem::size_of::<f64>()
        + (2 * n + 1) * std::mem::size_of::<Complex>()
        + std::mem::size_of::<Mist>();
    // Offset the stereo analysis grids by a quarter window. Both paths
    // still have n samples of algorithmic delay and a half-window hop.
    // This spreads otherwise simultaneous FFT work across sample frames.
    let initial_until = if channel & 1 == 0 { n / 2 } else { n / 4 };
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
        until: initial_until,
        initial_until,
        radius,
        persistence,
        info: info(bytes, n),
    }))
}
fn bin_weight(k: usize, nyquist: usize) -> f64 {
    if k == 0 || k == nyquist { 1.0 } else { 2.0 }
}

// Power is conserved across the one-sided spectrum before temporal smoothing
// and phase reconstruction, including DC and Nyquist.
fn power_prefix(frame: &[Complex], radius: usize, prefix: &mut [f64]) {
    let nyquist = frame.len() / 2;
    prefix[0] = 0.0;
    for k in 0..=nyquist {
        let z = frame[k];
        let width = (k + radius).min(nyquist) - k.saturating_sub(radius) + 1;
        let power = f64::from(z.re).powi(2) + f64::from(z.im).powi(2);
        prefix[k + 1] = prefix[k] + bin_weight(k, nyquist) * power / width as f64;
    }
}

fn blurred_magnitude(prefix: &[f64], k: usize, nyquist: usize, radius: usize) -> f32 {
    let lo = k.saturating_sub(radius);
    let hi = (k + radius).min(nyquist);
    let power = (prefix[hi + 1] - prefix[lo]).max(0.0);
    (power / bin_weight(k, nyquist)).sqrt() as f32
}

impl Mist {
    fn render(&mut self) {
        let n = self.input.len();
        for i in 0..n {
            self.frame[i] = Complex {
                re: self.input[(self.pos + i) & (n - 1)] * self.window[i],
                im: 0.0,
            };
        }
        fft(&mut self.frame, &self.roots, false);
        power_prefix(&self.frame, self.radius, &mut self.prefix);
        for k in 0..=n / 2 {
            let z = self.frame[k];
            let mag = z.re.hypot(z.im);
            if mag > 1e-12 {
                self.phase[k] = z.scale(1.0 / mag);
            } else if k % 2 != 0 {
                self.phase[k] = self.phase[k].scale(-1.0);
            }
        }
        for k in 0..=n / 2 {
            let mag = blurred_magnitude(&self.prefix, k, n / 2, self.radius);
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
            let at = (self.pos + i) & (n - 1);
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
        self.until = self.initial_until;
    }
    fn process(&mut self, x: f32) -> f32 {
        let y = self.output[self.pos];
        self.output[self.pos] = 0.0;
        self.input[self.pos] = finite(x);
        self.pos = (self.pos + 1) & (self.input.len() - 1);
        self.until -= 1;
        if self.until == 0 {
            self.render();
            self.until = self.input.len() / 2;
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_conserves_weighted_power_at_edges_and_interior() {
        let mut frame = vec![Complex::default(); 256];
        let mut prefix = vec![0.0; 130];
        for k in [0, 1, 64, 127, 128] {
            frame.fill(Complex::default());
            frame[k].re = 1.0;
            for radius in [1, 4, 32] {
                power_prefix(&frame, radius, &mut prefix);
                let energy = (0..=128)
                    .map(|i| {
                        bin_weight(i, 128)
                            * f64::from(blurred_magnitude(&prefix, i, 128, radius)).powi(2)
                    })
                    .sum::<f64>();
                assert!((energy - bin_weight(k, 128)).abs() < 1e-6);
            }
        }
    }
}
