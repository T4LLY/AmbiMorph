//! Prepared, fixed-configuration FDN. All main delay reads precede writes.
use crate::audio::PrepareSpec;
use crate::decay::{DecayCurve, LineDecay};
use crate::delay::{Delay, DelayLengths, MAX_LINES};
use crate::diffusion::{Diffuser, DiffusionConfig};
use crate::spatial::SpatialConfig;

#[derive(Clone, Debug)]
pub struct NetworkConfig {
    pub lengths: DelayLengths,
    pub diffusion: DiffusionConfig,
    pub decay: DecayCurve,
    pub spatial: SpatialConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkError {
    Delay,
    Diffusion,
    Decay,
    Spatial,
}

#[derive(Debug)]
pub struct Network {
    delays: Vec<Delay>,
    decay: Vec<LineDecay>,
    diffuser: Diffuser,
    spatial: SpatialConfig,
    faulted: bool,
}

fn finite_signal(x: f32) -> f32 {
    if x.is_finite() && !x.is_subnormal() {
        x
    } else {
        0.0
    }
}

impl Network {
    /// Control-side only. The caller must build replacement networks off the
    /// callback; structural transitions are not implemented by this type.
    pub fn prepare(spec: PrepareSpec, config: &NetworkConfig) -> Result<Self, NetworkError> {
        let rate = spec.sample_rate();
        let lengths = config.lengths.samples();
        if config.lengths.sample_rate() != rate
            || lengths.iter().any(|&d| d == 0 || d > rate as usize)
        {
            return Err(NetworkError::Delay);
        }
        let decay = lengths
            .iter()
            .map(|&d| LineDecay::new(&config.decay, d, rate).ok_or(NetworkError::Decay))
            .collect::<Result<Vec<_>, _>>()?;
        let diffuser = Diffuser::new(&config.diffusion, lengths.len(), rate, config.decay.seconds)
            .ok_or(NetworkError::Diffusion)?;
        let spatial = config
            .spatial
            .prepare(lengths.len())
            .ok_or(NetworkError::Spatial)?;
        Ok(Self {
            delays: lengths.iter().map(|&d| Delay::new(d)).collect(),
            decay,
            diffuser,
            spatial,
            faulted: false,
        })
    }

    /// Minimum static safety gain; 1 means no extra attenuation. This is not
    /// an RT60 measurement. Spectral/scattering combinations remain approximate.
    pub fn compensation(&self) -> f32 {
        self.decay
            .iter()
            .map(|d| d.compensation)
            .fold(1.0, f32::min)
    }

    pub fn faulted(&self) -> bool {
        self.faulted
    }

    pub fn reset(&mut self) {
        self.delays.iter_mut().for_each(Delay::reset);
        self.decay.iter_mut().for_each(LineDecay::reset);
        self.diffuser.reset();
        self.faulted = false;
    }

    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.faulted {
            return [0.0; 2];
        }
        let input = input.map(finite_signal);
        let n = self.delays.len();
        let mut read = [0.0; MAX_LINES];
        for (value, delay) in read.iter_mut().zip(&self.delays) {
            *value = delay.read();
        }
        let output = self.spatial.collect(&read[..n]);
        let mut feedback = read;
        for (value, filter) in feedback.iter_mut().zip(&mut self.decay) {
            *value = filter.tick(*value);
        }
        self.diffuser.process(&mut feedback[..n]);
        for (i, value) in feedback[..n].iter_mut().enumerate() {
            *value += self.spatial.inject(i, input);
        }
        if !output.iter().chain(&feedback[..n]).all(|v| v.is_finite()) {
            // Latch: avoid scanning/clearing large buffers in response to a
            // fault on the callback. Host reset or a replacement is required.
            self.faulted = true;
            return [0.0; 2];
        }
        for (delay, value) in self.delays.iter_mut().zip(feedback) {
            delay.write(finite_signal(value));
        }
        output.map(finite_signal)
    }

    pub fn widen(&self, frame: [f32; 2]) -> [f32; 2] {
        self.spatial.widen(frame)
    }
}
