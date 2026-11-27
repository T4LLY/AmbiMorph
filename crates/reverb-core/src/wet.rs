//! Prepared wet-only path. Predelay/early reflections never touch dry audio.
use crate::audio::PrepareSpec;
use crate::delay::Delay;
use crate::eq::{EqBand, StereoEq};
use crate::freeze::{FreezeError, FreezeSettings};
use crate::network::{Network, NetworkConfig, NetworkError};
use crate::reflections::{ReflectionConfig, Reflections};
use crate::temporal::{Exciter, InputDiffusion, InputDiffusionConfig, TemporalConfig};

#[derive(Clone, Debug)]
pub struct SecondaryTankConfig {
    pub network: NetworkConfig,
    /// Linear share of the late output. Both tanks remain excited.
    pub balance: f32,
}

#[derive(Clone, Debug)]
pub struct WetConfig {
    pub network: NetworkConfig,
    pub secondary: Option<SecondaryTankConfig>,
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
    secondary: Option<(Network, f32)>,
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
        let secondary = config
            .secondary
            .as_ref()
            .map(|tank| {
                if !(0.0..=1.0).contains(&tank.balance) {
                    return Err(WetError::InvalidParameter);
                }
                let network = Network::prepare(spec, &tank.network).map_err(WetError::Network)?;
                Ok((network, tank.balance))
            })
            .transpose()?;
        let samples = (config.pre_delay_ms * rate / 1000.0).round() as usize;
        Ok(Self {
            network: Network::prepare(spec, &config.network).map_err(WetError::Network)?,
            secondary,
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

    pub fn secondary_network(&self) -> Option<&Network> {
        self.secondary.as_ref().map(|(network, _)| network)
    }

    pub fn secondary_network_mut(&mut self) -> Option<&mut Network> {
        self.secondary.as_mut().map(|(network, _)| network)
    }

    pub fn set_freeze(&mut self, settings: FreezeSettings) -> Result<(), FreezeError> {
        self.network.validate_freeze(settings)?;
        if let Some(secondary) = self.secondary_network() {
            secondary.validate_freeze(settings)?;
        }
        self.network.set_freeze(settings)?;
        if let Some(secondary) = self.secondary_network_mut() {
            secondary.set_freeze(settings)?;
        }
        Ok(())
    }

    pub fn freeze_active(&self) -> bool {
        self.network.freeze_active() || self.secondary_network().is_some_and(Network::freeze_active)
    }

    pub fn active_modules(&self) -> usize {
        self.network.active_modules() + self.secondary_network().map_or(0, Network::active_modules)
    }

    pub fn chain_memory_bytes(&self) -> usize {
        self.network.chain_memory_bytes()
            + self
                .secondary_network()
                .map_or(0, Network::chain_memory_bytes)
    }

    pub fn chain_transition_active(&self) -> bool {
        self.network.chain_transition_active()
            || self
                .secondary_network()
                .is_some_and(Network::chain_transition_active)
    }

    pub fn reset(&mut self) {
        self.network.reset();
        if let Some(secondary) = self.secondary_network_mut() {
            secondary.reset();
        }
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
        self.secondary_network()
            .map_or(self.network.compensation(), |secondary| {
                self.network.compensation().min(secondary.compensation())
            })
    }
    pub fn faulted(&self) -> bool {
        self.network.faulted() || self.secondary_network().is_some_and(Network::faulted)
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let x = self.prepare_input(x);
        let wet = self.process_algorithmic(x);
        self.finish_output(wet)
    }

    /// Shared input gain, EQ and intentional predelay.
    pub fn prepare_input(&mut self, x: [f32; 2]) -> [f32; 2] {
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
        x
    }

    /// Algorithmic branch only, without common input or output processing.
    pub fn process_algorithmic(&mut self, x: [f32; 2]) -> [f32; 2] {
        let early = self.reflections.tick(x);
        let send = self.reflections.late_send;
        let late = self.process_late_network([x[0] + early[0] * send, x[1] + early[1] * send]);
        self.network.widen([
            early[0] * self.early_gain + late[0] * self.late_gain,
            early[1] * self.early_gain + late[1] * self.late_gain,
        ])
    }

    /// Late FDN alone: no built-in early reflections or early-to-late send.
    pub fn process_late_only(&mut self, x: [f32; 2]) -> [f32; 2] {
        let late = self.process_late_network(x);
        self.network.widen(late.map(|v| v * self.late_gain))
    }

    fn process_late_network(&mut self, x: [f32; 2]) -> [f32; 2] {
        let excitation = self.exciter.process(x);
        let excitation = self.input_diffusion.process(excitation);
        let mut late = self.network.process(excitation);
        if let Some((secondary, balance)) = &mut self.secondary {
            let b = secondary.process(excitation);
            late = std::array::from_fn(|i| late[i] * (1.0 - *balance) + b[i] * *balance);
        }
        late
    }

    pub fn finish_output(&mut self, wet: [f32; 2]) -> [f32; 2] {
        self.output_eq
            .process(wet)
            .map(|v| if v.is_finite() { v } else { 0.0 })
    }
}
