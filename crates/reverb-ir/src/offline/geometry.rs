use super::{Job, OfflineError, bands::Bank, generate::add_tap, work::finite};
use crate::IrAsset;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Wall {
    /// Energy absorption coefficient per band, in [0, 1].
    pub absorption: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Receiver {
    pub position_m: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub rate: u32,
    pub frames: usize,
    pub dimensions_m: [f64; 3],
    pub sources_m: Vec<[f64; 3]>,
    pub receivers: Vec<Receiver>,
    pub speed_m_s: f64,
    pub band_edges_hz: Vec<f64>,
    /// X low/high, Y low/high, Z low/high.
    pub walls: [Wall; 6],
    pub max_order: u32,
    pub include_direct: bool,
    /// Reference distance for 1/r pressure scaling. No gain normalization.
    pub reference_distance_m: f64,
}

fn valid_point(point: [f64; 3], dimensions: [f64; 3]) -> bool {
    point
        .iter()
        .zip(dimensions)
        .all(|(&p, d)| p.is_finite() && p > 0.0 && p < d)
}

fn image(n: i32, length: f64, source: f64) -> f64 {
    f64::from(n) * length + if n % 2 == 0 { source } else { length - source }
}

fn hits(n: i32) -> [i32; 2] {
    let half = n.abs() / 2;
    let odd = n.abs() % 2;
    if n >= 0 {
        [half, half + odd]
    } else {
        [half + odd, half]
    }
}

/// Rectangular image-source model, ordered by total wall hits. Output paths
/// are receiver-major then source-minor (LL, LR, RL, RR for 2 x 2).
/// Frequency-dependent reflected taps use complementary causal bands.
/// No diffraction, scattering, air loss, directional radiation or HRTF.
pub fn generate_room(config: &Room, job: &mut Job<'_>) -> Result<IrAsset, OfflineError> {
    let inputs = config.sources_m.len();
    let outputs = config.receivers.len();
    if !matches!(inputs, 1 | 2)
        || !matches!(outputs, 1 | 2)
        || !config.speed_m_s.is_finite()
        || config.speed_m_s <= 0.0
        || !config.reference_distance_m.is_finite()
        || config.reference_distance_m <= 0.0
        || config
            .dimensions_m
            .iter()
            .any(|d| !d.is_finite() || *d <= 0.0)
        || config
            .sources_m
            .iter()
            .any(|&p| !valid_point(p, config.dimensions_m))
        || config
            .receivers
            .iter()
            .any(|r| !valid_point(r.position_m, config.dimensions_m))
    {
        return Err(OfflineError::InvalidParameter);
    }
    job.frames(config.frames, inputs * outputs)?;
    let bands = config.band_edges_hz.len() + 1;
    if config.walls.iter().any(|w| {
        w.absorption.len() != bands || w.absorption.iter().any(|a| !(0.0..=1.0).contains(a))
    }) {
        return Err(OfflineError::InvalidParameter);
    }
    let order = i32::try_from(config.max_order).map_err(|_| OfflineError::ResourceLimit)?;
    if order == i32::MAX {
        return Err(OfflineError::ResourceLimit);
    }
    let cells = config
        .frames
        .checked_mul(bands)
        .ok_or(OfflineError::ResourceLimit)?;
    if cells > isize::MAX as usize / 8 {
        return Err(OfflineError::ResourceLimit);
    }
    let mut bank = Bank::new(config.rate, &config.band_edges_hz, job)?;
    let mut result = Vec::with_capacity(inputs * outputs);
    for receiver in &config.receivers {
        for &source in &config.sources_m {
            job.step(cells as u64)?;
            let mut taps = vec![vec![0.0; config.frames]; bands];
            let mut direct = vec![0.0; config.frames];
            for x in -order..=order {
                job.step(1)?;
                let y_max = order - x.abs();
                for y in -y_max..=y_max {
                    job.step(1)?;
                    let z_max = y_max - y.abs();
                    for z in -z_max..=z_max {
                        job.step(bands as u64)?;
                        let indices = [x, y, z];
                        let is_direct = indices == [0; 3];
                        if is_direct && !config.include_direct {
                            continue;
                        }
                        let distance = indices
                            .iter()
                            .enumerate()
                            .map(|(axis, &n)| {
                                let p = image(n, config.dimensions_m[axis], source[axis]);
                                (p - receiver.position_m[axis]).powi(2)
                            })
                            .sum::<f64>()
                            .sqrt();
                        if !distance.is_finite() || distance <= 0.0 {
                            return Err(OfflineError::InvalidParameter);
                        }
                        let delay = distance / config.speed_m_s * f64::from(config.rate);
                        let gain = config.reference_distance_m / distance;
                        if is_direct {
                            add_tap(&mut direct, delay, gain)?;
                            continue;
                        }
                        for (band, data) in taps.iter_mut().enumerate() {
                            let mut weight = gain;
                            for (axis, n) in indices.into_iter().enumerate() {
                                for (side, count) in hits(n).into_iter().enumerate() {
                                    let reflect = (1.0
                                        - config.walls[axis * 2 + side].absorption[band])
                                        .sqrt();
                                    weight *= reflect.powi(count);
                                }
                            }
                            add_tap(data, delay, weight)?;
                        }
                    }
                }
            }
            let mut split = vec![0.0; bands];
            for (index, data) in taps.iter().enumerate() {
                bank.reset();
                for (sum, &value) in direct.iter_mut().zip(data) {
                    job.step(bands as u64)?;
                    bank.split(value, &mut split);
                    *sum += split[index];
                }
            }
            job.step(config.frames as u64)?;
            result.push(
                direct
                    .into_iter()
                    .map(finite)
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }
    }
    Ok(IrAsset::from_channels(
        config.rate,
        result,
        job.max_frames(),
    )?)
}
