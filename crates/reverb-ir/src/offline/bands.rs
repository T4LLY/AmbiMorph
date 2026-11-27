use super::{Job, OfflineError, work::finite};
use crate::IrAsset;
use std::f64::consts::TAU;

/// Complementary first-order bands. Their sum reconstructs the source;
/// adjacent bands overlap, so fitted decay values are estimates.
pub(crate) struct Bank {
    alpha: Vec<f64>,
    state: Vec<f64>,
}
impl Bank {
    pub(crate) fn new(rate: u32, edges: &[f64], job: &mut Job<'_>) -> Result<Self, OfflineError> {
        job.step(edges.len() as u64)?;
        if rate == 0
            || edges
                .iter()
                .any(|&f| !f.is_finite() || f <= 0.0 || f >= f64::from(rate) / 2.0)
            || edges.windows(2).any(|w| w[0] >= w[1])
        {
            return Err(OfflineError::InvalidParameter);
        }
        Ok(Self {
            alpha: edges
                .iter()
                .map(|f| -(-TAU * f / f64::from(rate)).exp_m1())
                .collect(),
            state: vec![0.0; edges.len()],
        })
    }
    pub(crate) fn split(&mut self, input: f64, output: &mut [f64]) {
        let mut previous = 0.0;
        for ((state, alpha), band) in self
            .state
            .iter_mut()
            .zip(&self.alpha)
            .zip(output.iter_mut())
        {
            *state += alpha * (input - *state);
            *band = *state - previous;
            previous = *state;
        }
        output[self.state.len()] = input - previous;
    }
    pub(crate) fn reset(&mut self) {
        self.state.fill(0.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DecayAnalysis {
    /// Regression bounds relative to integrated energy, e.g. -5 and -25 dB.
    pub upper_db: f64,
    pub lower_db: f64,
    pub min_points: usize,
    /// Minimum accepted R², supplied by caller.
    pub min_r_squared: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandMeasurement {
    pub rt60_seconds: Option<f64>,
    pub r_squared: Option<f64>,
}

fn validate(config: DecayAnalysis) -> Result<(), OfflineError> {
    if !config.upper_db.is_finite()
        || !config.lower_db.is_finite()
        || config.upper_db >= 0.0
        || config.lower_db >= config.upper_db
        || config.min_points < 2
        || !(0.0..=1.0).contains(&config.min_r_squared)
    {
        return Err(OfflineError::InvalidParameter);
    }
    Ok(())
}

/// Integrated squared response (Schroeder), summing channel energies without
/// cancellation. Reports unmeasurable bands instead of substituting values.
/// Finite IR truncation and noise can bias the estimate; no noise-floor
/// extrapolation or automatic denoising is claimed.
pub fn analyze(
    asset: &IrAsset,
    edges: &[f64],
    config: DecayAnalysis,
    job: &mut Job<'_>,
) -> Result<Vec<BandMeasurement>, OfflineError> {
    validate(config)?;
    let mut bank = Bank::new(asset.sample_rate(), edges, job)?;
    let count = edges.len() + 1;
    let frames = asset.frames();
    job.frames(frames, asset.channels().len())?;
    let cells = frames
        .checked_mul(count)
        .ok_or(OfflineError::ResourceLimit)?;
    if cells > isize::MAX as usize / 8 {
        return Err(OfflineError::ResourceLimit);
    }
    job.step(cells as u64)?;
    let mut energy = vec![vec![0.0; frames]; count];
    let mut split = vec![0.0; count];
    for channel in asset.channels() {
        bank.reset();
        for (i, &sample) in channel.iter().enumerate() {
            job.step(count as u64)?;
            bank.split(f64::from(sample), &mut split);
            for (band, value) in energy.iter_mut().zip(&split) {
                band[i] += value * value;
            }
        }
    }
    energy
        .iter_mut()
        .map(|band| {
            let mut sum = 0.0;
            for value in band.iter_mut().rev() {
                job.step(1)?;
                sum += *value;
                *value = sum;
            }
            fit(band, asset.sample_rate(), config, job)
        })
        .collect()
}

fn fit(
    energy: &[f64],
    rate: u32,
    config: DecayAnalysis,
    job: &mut Job<'_>,
) -> Result<BandMeasurement, OfflineError> {
    let missing = BandMeasurement {
        rt60_seconds: None,
        r_squared: None,
    };
    if energy[0] <= 0.0 {
        return Ok(missing);
    }
    let mut n = 0.0;
    let (mut mx, mut my, mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, &e) in energy.iter().enumerate() {
        job.step(1)?;
        let db = 10.0 * (e / energy[0]).log10();
        if db < config.lower_db || db > config.upper_db {
            continue;
        }
        let x = i as f64 / f64::from(rate);
        n += 1.0;
        let dx = x - mx;
        let dy = db - my;
        mx += dx / n;
        my += dy / n;
        xx += dx * (x - mx);
        yy += dy * (db - my);
        xy += dx * (db - my);
    }
    if n < config.min_points as f64 || xx <= 0.0 || yy <= 0.0 || xy >= 0.0 {
        return Ok(missing);
    }
    let r2 = (xy * xy / (xx * yy)).clamp(0.0, 1.0);
    let rt = -60.0 * xx / xy;
    Ok(BandMeasurement {
        rt60_seconds: (r2 >= config.min_r_squared && rt.is_finite()).then_some(rt),
        r_squared: Some(r2),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BandDecay {
    pub target_seconds: f64,
    /// Explicit cap on amplification of late samples. 1 means no boosting.
    pub max_gain: f64,
}

/// Apply measured-to-target exponential correction independently in each band.
/// No claim of exact RT60 after recombination; callers should re-measure.
/// Unmeasurable source bands reject the operation transactionally.
pub fn edit_decay(
    asset: &IrAsset,
    edges: &[f64],
    targets: &[BandDecay],
    config: DecayAnalysis,
    job: &mut Job<'_>,
) -> Result<IrAsset, OfflineError> {
    if targets.len() != edges.len() + 1
        || targets.iter().any(|t| {
            !t.target_seconds.is_finite()
                || t.target_seconds <= 0.0
                || !t.max_gain.is_finite()
                || t.max_gain < 1.0
        })
    {
        return Err(OfflineError::InvalidParameter);
    }
    let measured = analyze(asset, edges, config, job)?;
    let slopes: Vec<f64> = measured
        .iter()
        .zip(targets)
        .map(|(m, t)| {
            let source = m.rt60_seconds.ok_or(OfflineError::Unmeasurable)?;
            let slope = -3.0 * (1.0 / t.target_seconds - 1.0 / source);
            if slope.is_finite() {
                Ok(slope)
            } else {
                Err(OfflineError::InvalidParameter)
            }
        })
        .collect::<Result<_, _>>()?;
    let mut bank = Bank::new(asset.sample_rate(), edges, job)?;
    job.frames(asset.frames(), asset.channels().len())?;
    let mut split = vec![0.0; targets.len()];
    let mut output = Vec::with_capacity(asset.channels().len());
    for channel in asset.channels() {
        bank.reset();
        let mut result = Vec::with_capacity(channel.len());
        for (i, &value) in channel.iter().enumerate() {
            job.step(targets.len() as u64)?;
            bank.split(f64::from(value), &mut split);
            let time = i as f64 / f64::from(asset.sample_rate());
            let sum = split
                .iter()
                .zip(&slopes)
                .zip(targets)
                .map(|((v, slope), target)| {
                    v * 10.0_f64.powf((slope * time).min(target.max_gain.log10()))
                })
                .sum();
            result.push(finite(sum)?);
        }
        output.push(result);
    }
    Ok(IrAsset::from_channels(
        asset.sample_rate(),
        output,
        job.max_frames(),
    )?)
}

/// Static IR filtering, not a time-varying post-convolution filter.
/// Unity gains reconstruct the original through the complementary bank.
pub fn edit_band_gain(
    asset: &IrAsset,
    edges: &[f64],
    gains: &[f64],
    job: &mut Job<'_>,
) -> Result<IrAsset, OfflineError> {
    if gains.len() != edges.len() + 1 || gains.iter().any(|g| !g.is_finite() || *g < 0.0) {
        return Err(OfflineError::InvalidParameter);
    }
    let mut bank = Bank::new(asset.sample_rate(), edges, job)?;
    job.frames(asset.frames(), asset.channels().len())?;
    let mut output = Vec::with_capacity(asset.channels().len());
    let mut split = vec![0.0; gains.len()];
    for channel in asset.channels() {
        bank.reset();
        let mut result = Vec::with_capacity(channel.len());
        for &sample in channel {
            job.step(gains.len() as u64)?;
            bank.split(f64::from(sample), &mut split);
            result.push(finite(split.iter().zip(gains).map(|(v, g)| v * g).sum())?);
        }
        output.push(result);
    }
    Ok(IrAsset::from_channels(
        asset.sample_rate(),
        output,
        job.max_frames(),
    )?)
}
