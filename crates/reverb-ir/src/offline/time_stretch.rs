//! Offline WSOLA-style duration change, with shared channel alignment.
use super::{Job, OfflineError, work::finite};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PitchPreservingStretch {
    pub ratio: f64,
    pub window_ms: f64,
}

pub(super) fn render(
    data: &[Vec<f32>],
    rate: u32,
    config: PitchPreservingStretch,
    job: &mut Job<'_>,
) -> Result<Vec<Vec<f32>>, OfflineError> {
    if !(0.25..=4.0).contains(&config.ratio) || !(10.0..=100.0).contains(&config.window_ms) {
        return Err(OfflineError::InvalidParameter);
    }
    let input_len = data[0].len();
    if config.ratio == 1.0 {
        job.frames(input_len, data.len())?;
        return Ok(data.to_vec());
    }
    let length = (input_len as f64 * config.ratio).ceil();
    if length > job.max_frames() as f64 {
        return Err(OfflineError::ResourceLimit);
    }
    let length = length as usize;
    let window = ((f64::from(rate) * config.window_ms / 1000.0).round() as usize)
        .min(input_len.min(length) / 2);
    if window < 4 {
        return Err(OfflineError::InvalidParameter);
    }
    let hop = window / 2;
    let search = (window / 8).min((rate / 200) as usize);
    job.frames(length, data.len())?;
    let mut output = vec![vec![0.0; length]; data.len()];
    for (out, src) in output.iter_mut().zip(data) {
        out[..window].copy_from_slice(&src[..window]);
    }
    let last_in = input_len - window;
    let last_out = length - window;
    let mut previous = 0;
    while previous < last_out {
        let start = (previous + hop).min(last_out);
        let overlap = previous + window - start;
        let predicted = ((start as f64 / last_out as f64) * last_in as f64).round() as usize;
        // Anchor the first and last windows. All channels share a single
        // alignment so the edit never shifts one channel against another.
        let source = if start == last_out {
            last_in
        } else {
            align(
                data, &output, start, overlap, predicted, search, last_in, job,
            )?
        };
        for (out, src) in output.iter_mut().zip(data) {
            job.step(window as u64)?;
            for i in 0..overlap {
                let w = i as f64 / (overlap - 1) as f64;
                out[start + i] =
                    finite(f64::from(out[start + i]) * (1.0 - w) + f64::from(src[source + i]) * w)?;
            }
            out[start + overlap..start + window]
                .copy_from_slice(&src[source + overlap..source + window]);
        }
        previous = start;
    }
    Ok(output)
}

// Coarse-to-fine normalized correlation. Use f64 so even large finite input
// amplitudes do not overflow the dot products. Silence falls back to predicted.
#[allow(clippy::too_many_arguments)]
fn align(
    data: &[Vec<f32>],
    output: &[Vec<f32>],
    start: usize,
    overlap: usize,
    predicted: usize,
    search: usize,
    last_in: usize,
    job: &mut Job<'_>,
) -> Result<usize, OfflineError> {
    let low = predicted.saturating_sub(search);
    let high = predicted.saturating_add(search).min(last_in);
    let mut score = |at: usize, stride: usize| -> Result<f64, OfflineError> {
        job.step((overlap.div_ceil(stride) * data.len()) as u64)?;
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for (src, out) in data.iter().zip(output) {
            for i in (0..overlap).step_by(stride) {
                let x = f64::from(src[at + i]);
                let y = f64::from(out[start + i]);
                xy += x * y;
                xx += x * x;
                yy += y * y;
            }
        }
        Ok(if xx > 1e-24 && yy > 1e-24 {
            xy / (xx * yy).sqrt()
        } else {
            -2.0
        })
    };
    let mut best = predicted;
    let mut best_score = score(best, 4)?;
    for candidate in (low..=high).step_by(4) {
        let value = score(candidate, 4)?;
        if value > best_score {
            best = candidate;
            best_score = value;
        }
    }
    let fine_low = best.saturating_sub(3).max(low);
    let fine_high = best.saturating_add(3).min(high);
    best_score = score(best, 1)?;
    for candidate in fine_low..=fine_high {
        let value = score(candidate, 1)?;
        if value > best_score {
            best = candidate;
            best_score = value;
        }
    }
    Ok(best)
}
