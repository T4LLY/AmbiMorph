use super::{
    ALGORITHM_VERSION, BandDecay, DecayAnalysis, Job, OfflineError, edit_band_gain, edit_decay,
    work::finite,
};
use crate::IrAsset;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stretch {
    /// Duration multiplier. This is varispeed (pitch changes), not a pitch-preserving algorithm.
    pub ratio: f64,
    pub sinc_radius: usize,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Edit {
    Trim {
        start: usize,
        end: usize,
    },
    Reverse,
    Stretch(Stretch),
    PitchPreservingStretch(super::PitchPreservingStretch),
    /// Linear amplitude envelope, fades defined in frames of the current stage.
    Envelope {
        fade_in: usize,
        fade_out: usize,
    },
    GainDb(f64),
    /// Linked peak normalization, preserving inter-channel balance.
    NormalizePeak,
    BandGain {
        edges_hz: Vec<f64>,
        gains: Vec<f64>,
    },
    SpectralDecay {
        edges_hz: Vec<f64>,
        bands: Vec<BandDecay>,
        analysis: DecayAnalysis,
    },
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EditRecipe {
    pub version: u32,
    pub original_id: u64,
    /// Applied in explicit caller-provided order; indices refer to the current stage.
    pub edits: Vec<Edit>,
}

pub fn render_edits(
    original: &IrAsset,
    recipe: &EditRecipe,
    job: &mut Job<'_>,
) -> Result<IrAsset, OfflineError> {
    if recipe.version != ALGORITHM_VERSION || recipe.original_id != original.content_id() {
        return Err(OfflineError::Incompatible);
    }
    let rate = original.sample_rate();
    job.frames(original.frames(), original.channels().len())?;
    let mut data = original.channels().to_vec();
    for edit in &recipe.edits {
        job.step(1)?;
        let frames = data[0].len();
        match edit {
            Edit::Trim { start, end } => {
                if start >= end || *end > frames {
                    return Err(OfflineError::InvalidParameter);
                }
                job.frames(*end - *start, data.len())?;
                for channel in &mut data {
                    *channel = channel[*start..*end].to_vec();
                }
            }
            Edit::Reverse => {
                for channel in &mut data {
                    job.step(channel.len() as u64)?;
                    channel.reverse();
                }
            }
            Edit::Stretch(config) => data = stretch(&data, *config, job)?,
            Edit::PitchPreservingStretch(config) => {
                data = super::time_stretch::render(&data, rate, *config, job)?;
            }
            Edit::Envelope { fade_in, fade_out } => {
                if fade_in.checked_add(*fade_out).is_none_or(|n| n > frames) {
                    return Err(OfflineError::InvalidParameter);
                }
                for channel in &mut data {
                    for (i, value) in channel.iter_mut().enumerate() {
                        job.step(1)?;
                        let gain = if i < *fade_in {
                            i as f64 / *fade_in as f64
                        } else if i >= frames - *fade_out {
                            (frames - 1 - i) as f64 / *fade_out as f64
                        } else {
                            1.0
                        };
                        *value = finite(f64::from(*value) * gain)?;
                    }
                }
            }
            Edit::BandGain { edges_hz, gains } => {
                job.frames(frames, data.len())?;
                let input = IrAsset::from_channels(rate, data, job.max_frames())?;
                let result = edit_band_gain(&input, edges_hz, gains, job)?;
                job.frames(result.frames(), result.channels().len())?;
                data = result.channels().to_vec();
            }
            Edit::SpectralDecay {
                edges_hz,
                bands,
                analysis,
            } => {
                job.frames(frames, data.len())?;
                let input = IrAsset::from_channels(rate, data, job.max_frames())?;
                let result = edit_decay(&input, edges_hz, bands, *analysis, job)?;
                job.frames(result.frames(), result.channels().len())?;
                data = result.channels().to_vec();
            }
            Edit::NormalizePeak => {
                let mut peak = 0.0_f32;
                for channel in &data {
                    for &value in channel {
                        job.step(1)?;
                        peak = peak.max(value.abs());
                    }
                }
                if peak > 0.0 {
                    for channel in &mut data {
                        for value in channel {
                            job.step(1)?;
                            *value = finite(f64::from(*value) / f64::from(peak))?;
                        }
                    }
                }
            }
            Edit::GainDb(db) => {
                let gain = 10.0_f64.powf(*db / 20.0);
                if !db.is_finite() || !gain.is_finite() {
                    return Err(OfflineError::InvalidParameter);
                }
                for channel in &mut data {
                    for value in channel {
                        job.step(1)?;
                        *value = finite(f64::from(*value) * gain)?;
                    }
                }
            }
        }
    }
    job.step(1)?;
    Ok(IrAsset::from_channels(rate, data, job.max_frames())?)
}

fn stretch(
    data: &[Vec<f32>],
    config: Stretch,
    job: &mut Job<'_>,
) -> Result<Vec<Vec<f32>>, OfflineError> {
    if !config.ratio.is_finite() || config.ratio <= 0.0 || config.sinc_radius == 0 {
        return Err(OfflineError::InvalidParameter);
    }
    if config.ratio == 1.0 {
        job.frames(data[0].len(), data.len())?;
        return Ok(data.to_vec());
    }
    let length = (data[0].len() as f64 * config.ratio).ceil();
    let cutoff = config.ratio.min(1.0);
    let support = config.sinc_radius as f64 / cutoff;
    if length > job.max_frames() as f64 || support >= i64::MAX as f64 / 4.0 {
        return Err(OfflineError::ResourceLimit);
    }
    let frames = length as usize;
    job.frames(frames, data.len())?;
    let mut result = Vec::with_capacity(data.len());
    for channel in data {
        let mut output = Vec::with_capacity(frames);
        for i in 0..frames {
            job.step(1)?;
            let time = i as f64 / config.ratio;
            let start = ((time - support).ceil() as i64).max(0);
            let end = ((time + support).floor() as i64).min(channel.len() as i64 - 1);
            let mut sum = 0.0;
            for k in start..=end {
                job.step(1)?;
                let t = time - k as f64;
                let x = PI * cutoff * t;
                let sinc = if x.abs() < 1.0e-12 { 1.0 } else { x.sin() / x };
                let window = 0.5 + 0.5 * (PI * t / support).cos();
                sum += f64::from(channel[k as usize]) * cutoff * sinc * window;
            }
            output.push(finite(sum)?);
        }
        result.push(output);
    }
    Ok(result)
}

/// Min/max waveform bins. All channels share the same time axis.
pub fn waveform(
    asset: &IrAsset,
    bins: usize,
    job: &mut Job<'_>,
) -> Result<Vec<Vec<[f32; 2]>>, OfflineError> {
    if bins == 0 {
        return Err(OfflineError::InvalidParameter);
    }
    let bins = bins.min(asset.frames());
    job.frames(bins, asset.channels().len())?;
    let mut output = Vec::with_capacity(asset.channels().len());
    for channel in asset.channels() {
        let mut values = Vec::with_capacity(bins);
        for i in 0..bins {
            let start = (i as u128 * channel.len() as u128 / bins as u128) as usize;
            let end = ((i + 1) as u128 * channel.len() as u128 / bins as u128) as usize;
            job.step((end - start) as u64)?;
            let range = channel[start..end]
                .iter()
                .fold([f32::INFINITY, f32::NEG_INFINITY], |[lo, hi], &x| {
                    [lo.min(x), hi.max(x)]
                });
            values.push(range);
        }
        output.push(values);
    }
    Ok(output)
}
