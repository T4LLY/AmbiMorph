use crate::{IrAsset, IrError};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ResampleGain {
    /// Reconstruct the sampled waveform without rate-dependent scaling.
    Waveform,
    /// Scale taps by old/new sample rate to approximate equal FIR DC gain.
    ImpulseArea,
}

/// Windowed sinc with an anti-alias cutoff. Radius is explicit; no product
/// quality preset is chosen. Use zero extension, no peak normalization.
pub(crate) fn resample(
    asset: &IrAsset,
    rate: u32,
    radius: usize,
    max_frames: usize,
    gain: ResampleGain,
) -> Result<IrAsset, IrError> {
    if rate == 0 || radius == 0 {
        return Err(IrError::InvalidRate);
    }
    let source_rate = asset.sample_rate();
    let ratio = f64::from(rate) / f64::from(source_rate);
    let frames = (asset.frames() as u128 * u128::from(rate)).div_ceil(u128::from(source_rate));
    let frames = usize::try_from(frames).map_err(|_| IrError::ResourceLimit)?;
    if frames > max_frames || frames > isize::MAX as usize / std::mem::size_of::<f32>() {
        return Err(IrError::ResourceLimit);
    }
    if source_rate == rate {
        return IrAsset::from_channels(rate, asset.channels().to_vec(), max_frames);
    }
    let cutoff = ratio.min(1.0);
    let support = radius as f64 / cutoff;
    // The caller controls radius and max frames. Reject ranges that cannot
    // safely be represented in the source index arithmetic.
    if support >= i64::MAX as f64 / 4.0 || asset.frames() > (i64::MAX / 4) as usize {
        return Err(IrError::ResourceLimit);
    }
    let scale = match gain {
        ResampleGain::Waveform => 1.0,
        ResampleGain::ImpulseArea => 1.0 / ratio,
    };
    let mut channels = Vec::with_capacity(asset.channels().len());
    for source in asset.channels() {
        let mut result = Vec::with_capacity(frames);
        for n in 0..frames {
            let time = n as f64 / ratio;
            let start = ((time - support).ceil() as i64).max(0);
            let end = ((time + support).floor() as i64).min(source.len() as i64 - 1);
            let mut sample = 0.0;
            for k in start..=end {
                let t = time - k as f64;
                let phase = PI * cutoff * t;
                let sinc = if phase.abs() < 1.0e-12 {
                    1.0
                } else {
                    phase.sin() / phase
                };
                let window = 0.5 + 0.5 * (PI * t / support).cos();
                sample += f64::from(source[k as usize]) * cutoff * sinc * window;
            }
            result.push((sample * scale) as f32);
        }
        channels.push(result);
    }
    IrAsset::from_channels(rate, channels, max_frames)
}
