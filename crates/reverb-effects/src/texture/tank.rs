//! Auxiliary dual-tank texture, independent of the host's main FDN and freeze.
use super::{info, range};
use reverb_core::audio::PrepareSpec;
use reverb_core::decay::DecayCurve;
use reverb_core::delay::DelayLengths;
use reverb_core::diffusion::DiffusionConfig;
use reverb_core::module::{PrepareError, PreparedInfo};
use reverb_core::network::{Network, NetworkConfig};
use reverb_core::spatial::SpatialConfig;
use reverb_parameters::DelayLines;

pub(super) struct DualTank {
    tanks: [Network; 2],
    balance: f32,
    info: PreparedInfo,
}

impl DualTank {
    pub(super) fn prepare(
        spec: PrepareSpec,
        short_s: f32,
        long_s: f32,
        size: f32,
        balance: f32,
    ) -> Result<Self, PrepareError> {
        let short_s = range(short_s, 0.1, 20.0)?;
        let long_s = range(long_s, short_s, 60.0)?;
        let size = range(size, 0.5, 2.0)?;
        let balance = range(balance, 0.0, 1.0)?;
        let make = |times: [f32; 4], decay, seed| {
            let lengths = DelayLengths::new(
                spec.sample_rate(),
                DelayLines::Four,
                &times.map(|x| x * size),
            )
            .map_err(|_| PrepareError::InvalidParameter)?;
            let bytes = lengths.samples().iter().sum::<usize>() * std::mem::size_of::<f32>();
            let config = NetworkConfig {
                lengths,
                diffusion: DiffusionConfig::Matrix,
                decay: DecayCurve::flat(decay),
                spatial: SpatialConfig::seeded(seed, 1.0),
            };
            let network =
                Network::prepare(spec, &config).map_err(|_| PrepareError::InvalidParameter)?;
            Ok::<_, PrepareError>((network, bytes))
        };
        let (short, a) = make([11.3, 17.9, 23.7, 31.1], short_s, 19)?;
        let (long, b) = make([37.1, 53.3, 71.9, 89.7], long_s, 73)?;
        // Includes main delay storage and inline network state; allocator and
        // other network bookkeeping overhead are not an exact heap census.
        Ok(Self {
            tanks: [short, long],
            balance,
            info: info(a + b + std::mem::size_of::<Self>(), 0),
        })
    }
    pub(super) fn info(&self) -> PreparedInfo {
        self.info
    }
    pub(super) fn reset(&mut self) {
        self.tanks.iter_mut().for_each(Network::reset);
    }
    pub(super) fn process_modulated(&mut self, x: [f32; 2], offset: f32) -> [f32; 2] {
        let a = self.tanks[0].process(x);
        let b = self.tanks[1].process(x);
        let balance = (self.balance + offset).clamp(0.0, 1.0);
        std::array::from_fn(|i| a[i] * (1.0 - balance) + b[i] * balance)
    }
}
