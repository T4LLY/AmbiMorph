//! Prepared wet-only path. Predelay/early reflections never touch dry audio.
use crate::audio::PrepareSpec;
use crate::delay::Delay;
use crate::eq::{EqBand, StereoEq};
use crate::network::{Network, NetworkConfig, NetworkError};
use crate::reflections::{ReflectionConfig, Reflections};
use crate::temporal::{Exciter, InputDiffusion, InputDiffusionConfig, TemporalConfig};

#[derive(Clone, Debug)]
pub struct WetConfig {
    pub network: NetworkConfig,
    pub reflections: ReflectionConfig,
    pub pre_delay_ms: f32,
    pub temporal: TemporalConfig,
    pub input_diffusion: InputDiffusionConfig,
    pub early_gain: f32,
    pub late_gain: f32,
    pub input_gain_db: f32,
    pub input_eq: Vec<EqBand>,
    pub output_eq: Vec<EqBand>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WetError {
    Network(NetworkError),
    InvalidReflections,
    InvalidParameter,
}

#[derive(Debug)]
pub struct WetPath {
    network: Network,
    reflections: Reflections,
    predelay: Option<[Delay; 2]>,
    exciter: Exciter,
    input_diffusion: InputDiffusion,
    input_gain: f32,
    input_eq: StereoEq,
    output_eq: StereoEq,
    early_gain: f32,
    late_gain: f32,
}

impl WetPath {
    pub fn prepare(spec: PrepareSpec, config: &WetConfig) -> Result<Self, WetError> {
        let rate = spec.sample_rate();
        if !(0.0..=500.0).contains(&config.pre_delay_ms)
            || !(-60.0..=12.0).contains(&config.input_gain_db)
            || !(0.0..=1.0).contains(&config.early_gain)
            || !(0.0..=1.0).contains(&config.late_gain)
        {
            return Err(WetError::InvalidParameter);
        }
        let samples = (config.pre_delay_ms * rate / 1000.0).round() as usize;
        Ok(Self {
            network: Network::prepare(spec, &config.network).map_err(WetError::Network)?,
            exciter: Exciter::prepare(&config.temporal, rate).ok_or(WetError::InvalidParameter)?,
            input_diffusion: InputDiffusion::prepare(&config.input_diffusion, rate)
                .ok_or(WetError::InvalidParameter)?,
            reflections: Reflections::new(&config.reflections, rate)
                .ok_or(WetError::InvalidReflections)?,
            predelay: (samples > 0).then(|| [Delay::new(samples), Delay::new(samples)]),
            input_gain: 10.0_f32.powf(config.input_gain_db / 20.0),
            input_eq: StereoEq::prepare(&config.input_eq, rate)
                .ok_or(WetError::InvalidParameter)?,
            output_eq: StereoEq::prepare(&config.output_eq, rate)
                .ok_or(WetError::InvalidParameter)?,
            early_gain: config.early_gain,
            late_gain: config.late_gain,
        })
    }

    pub fn network(&self) -> &Network {
        &self.network
    }
    pub fn network_mut(&mut self) -> &mut Network {
        &mut self.network
    }

    pub fn reset(&mut self) {
        self.network.reset();
        self.reflections.reset();
        self.input_eq.reset();
        self.output_eq.reset();
        self.exciter.reset();
        self.input_diffusion.reset();
        if let Some(delays) = &mut self.predelay {
            delays.iter_mut().for_each(Delay::reset);
        }
    }

    pub fn compensation(&self) -> f32 {
        self.network.compensation()
    }
    pub fn faulted(&self) -> bool {
        self.network.faulted()
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut x = x.map(|v| {
            if v.is_finite() {
                v * self.input_gain
            } else {
                0.0
            }
        });
        x = x.map(|v| if v.is_finite() { v } else { 0.0 });
        x = self.input_eq.process(x);
        if let Some(d) = &mut self.predelay {
            x = [d[0].tick(x[0]), d[1].tick(x[1])];
        }
        let early = self.reflections.tick(x);
        let send = self.reflections.late_send;
        let excitation = self
            .exciter
            .process([x[0] + early[0] * send, x[1] + early[1] * send]);
        let late = self
            .network
            .process(self.input_diffusion.process(excitation));
        let wet = self.network.widen([
            early[0] * self.early_gain + late[0] * self.late_gain,
            early[1] * self.early_gain + late[1] * self.late_gain,
        ]);
        self.output_eq
            .process(wet)
            .map(|v| if v.is_finite() { v } else { 0.0 })
    }
}
