use super::{Job, OfflineError, work::finite};
use crate::IrAsset;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Alignment {
    /// Nonnegative leading zero padding; alignment does not crop any source.
    pub delay_a: usize,
    pub delay_b: usize,
    /// Explicit signed amplitude multipliers (negative reverses polarity).
    pub gain_a: f64,
    pub gain_b: f64,
}

/// Linear interpolation of aligned IRs. Channel ordering must already agree;
/// this function cannot infer mapping or acoustic phase from sample arrays.
/// The endpoints equal the aligned and zero-padded source responses.
pub fn morph(
    a: &IrAsset,
    b: &IrAsset,
    alignment: Alignment,
    amount: f64,
    job: &mut Job<'_>,
) -> Result<IrAsset, OfflineError> {
    if a.sample_rate() != b.sample_rate() || a.channels().len() != b.channels().len() {
        return Err(OfflineError::Incompatible);
    }
    if !(0.0..=1.0).contains(&amount)
        || !alignment.gain_a.is_finite()
        || !alignment.gain_b.is_finite()
    {
        return Err(OfflineError::InvalidParameter);
    }
    let length_a = a
        .frames()
        .checked_add(alignment.delay_a)
        .ok_or(OfflineError::ResourceLimit)?;
    let length_b = b
        .frames()
        .checked_add(alignment.delay_b)
        .ok_or(OfflineError::ResourceLimit)?;
    let frames = length_a.max(length_b);
    job.frames(frames, a.channels().len())?;
    let mut output = Vec::with_capacity(a.channels().len());
    for (a, b) in a.channels().iter().zip(b.channels()) {
        let mut data = Vec::with_capacity(frames);
        for i in 0..frames {
            job.step(1)?;
            let get = |data: &[f32], delay: usize| {
                i.checked_sub(delay)
                    .and_then(|i| data.get(i))
                    .copied()
                    .map_or(0.0, f64::from)
            };
            let left = get(a, alignment.delay_a) * alignment.gain_a * (1.0 - amount);
            let right = get(b, alignment.delay_b) * alignment.gain_b * amount;
            data.push(finite(left + right)?);
        }
        output.push(data);
    }
    Ok(IrAsset::from_channels(
        a.sample_rate(),
        output,
        job.max_frames(),
    )?)
}
