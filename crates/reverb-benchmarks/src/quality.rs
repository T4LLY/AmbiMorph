//! Offline response metrics. None of these measurements is a release threshold.
use reverb_ir::IrAsset;
use reverb_ir::offline::{BandMeasurement, DecayAnalysis, Job, JobControl, Limits, analyze};

#[derive(Debug)]
pub struct ResponseMetrics {
    pub peak: f64,
    pub energy: f64,
    pub correlation: Option<f64>,
    pub mono_energy_ratio: Option<f64>,
    pub echo_density: Option<f64>,
    pub half_energy_seconds: Option<f64>,
    pub last_100ms_energy_ratio: Option<f64>,
    pub decay: Vec<BandMeasurement>,
    pub flatness: Option<f64>,
    pub spectral_peaks_hz: Vec<f64>,
}

/// The response is finite and truncated at the caller's chosen duration.
/// Correlation is uncentered normalized cross-correlation; mono energy uses
/// the stereo-energy-equivalent duplicated (L+R)/2 fold-down. Echo density
/// is the mean fraction above local RMS, divided by the Gaussian reference.
pub fn measure(response: &[[f32; 2]], rate: u32) -> Option<ResponseMetrics> {
    if response.is_empty() || rate < 44_100 || response.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let (mut l2, mut r2, mut cross, mut peak) = (0.0, 0.0, 0.0, 0.0_f64);
    for &[l, r] in response {
        let (l, r) = (f64::from(l), f64::from(r));
        l2 += l * l;
        r2 += r * r;
        cross += l * r;
        peak = peak.max(l.abs()).max(r.abs());
    }
    let energy = l2 + r2;
    let correlation = (l2 > 0.0 && r2 > 0.0).then(|| (cross / (l2 * r2).sqrt()).clamp(-1.0, 1.0));
    let mono_energy_ratio =
        (energy > 0.0).then(|| ((energy + 2.0 * cross) / (2.0 * energy)).clamp(0.0, 1.0));
    let frame_energy = |frame: &[f32; 2]| frame.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>();
    let mut cumulative = 0.0;
    let half_energy_seconds = (energy > 0.0).then(|| {
        response
            .iter()
            .position(|frame| {
                cumulative += frame_energy(frame);
                cumulative >= energy * 0.5
            })
            .unwrap_or(response.len() - 1) as f64
            / f64::from(rate)
    });
    let last_frames = (rate as usize / 10).min(response.len());
    let last_100ms_energy_ratio = (energy > 0.0).then(|| {
        response[response.len() - last_frames..]
            .iter()
            .map(frame_energy)
            .sum::<f64>()
            / energy
    });
    let density_window = (rate as usize / 50).max(1);
    let mut density = 0.0;
    let mut windows = 0;
    for chunk in response[..response.len().min(rate as usize)].chunks_exact(density_window) {
        for ch in 0..2 {
            let rms = (chunk.iter().map(|x| f64::from(x[ch]).powi(2)).sum::<f64>()
                / chunk.len() as f64)
                .sqrt();
            if rms > 0.0 {
                let count = chunk
                    .iter()
                    .filter(|x| f64::from(x[ch]).abs() > rms)
                    .count();
                density += count as f64 / chunk.len() as f64 / 0.317_310_507_862_914;
                windows += 1;
            }
        }
    }
    let asset = IrAsset::from_channels(
        rate,
        vec![
            response.iter().map(|x| x[0]).collect(),
            response.iter().map(|x| x[1]).collect(),
        ],
        response.len(),
    )
    .ok()?;
    let control = JobControl::default();
    let mut job = Job::new(
        Limits {
            max_frames: response.len(),
            max_work: (response.len() as u64)
                .saturating_mul(64)
                .saturating_add(100),
        },
        &control,
    );
    let decay = analyze(
        &asset,
        &[250.0, 2000.0, 8000.0],
        DecayAnalysis {
            upper_db: -5.0,
            lower_db: -25.0,
            min_points: 32,
            min_r_squared: 0.9,
        },
        &mut job,
    )
    .ok()?;
    let (flatness, spectral_peaks_hz) = spectrum(response, rate);
    Some(ResponseMetrics {
        peak,
        energy,
        correlation,
        mono_energy_ratio,
        echo_density: (windows > 0).then(|| density / f64::from(windows)),
        half_energy_seconds,
        last_100ms_energy_ratio,
        decay,
        flatness,
        spectral_peaks_hz,
    })
}

/// Windowed DFT of up to eight active, non-overlapping frames in the first
/// second. Stereo powers are summed before flatness and peak extraction.
/// Peaks are observed spectral maxima, NOT estimated FDN eigenmodes.
fn spectrum(response: &[[f32; 2]], rate: u32) -> (Option<f64>, Vec<f64>) {
    const N: usize = 512;
    let mut power = [0.0; N / 2 + 1];
    let mut used = 0;
    for chunk in response[..response.len().min(rate as usize)].chunks_exact(N) {
        if chunk.iter().all(|&x| x == [0.0; 2]) {
            continue;
        }
        for (k, p) in power.iter_mut().enumerate() {
            let angle = std::f64::consts::TAU * k as f64 / N as f64;
            let (mut re, mut im) = ([0.0; 2], [0.0; 2]);
            for (i, x) in chunk.iter().enumerate() {
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * (i as f64 + 0.5) / N as f64).cos();
                let (s, c) = (angle * i as f64).sin_cos();
                for ch in 0..2 {
                    re[ch] += f64::from(x[ch]) * w * c;
                    im[ch] += f64::from(x[ch]) * w * s;
                }
            }
            *p += re.iter().chain(&im).map(|v| v * v).sum::<f64>();
        }
        used += 1;
        if used == 8 {
            break;
        }
    }
    let max = power.iter().copied().fold(0.0_f64, f64::max);
    if max <= 0.0 {
        return (None, Vec::new());
    }
    let mean = power.iter().sum::<f64>() / power.len() as f64;
    let geometric =
        (power.iter().map(|p| p.max(max * 1e-15).ln()).sum::<f64>() / power.len() as f64).exp();
    let mut peaks = (1..N / 2)
        .filter(|&k| power[k] > power[k - 1] && power[k] > power[k + 1])
        .collect::<Vec<_>>();
    peaks.sort_by(|&a, &b| power[b].total_cmp(&power[a]));
    (
        Some((geometric / mean).clamp(0.0, 1.0)),
        peaks
            .into_iter()
            .take(8)
            .map(|k| k as f64 * f64::from(rate) / N as f64)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_down_distinguishes_in_phase_and_antiphase() {
        for (sign, expected) in [(1.0, 1.0), (-1.0, 0.0)] {
            let response = [[0.5, 0.5 * sign]; 1024];
            let m = measure(&response, 48_000).unwrap();
            assert_eq!(m.correlation, Some(f64::from(sign)));
            assert_eq!(m.mono_energy_ratio, Some(expected));
            assert_eq!(m.energy, 512.0);
        }
        let m = measure(&[[0.0; 2]; 1024], 48_000).unwrap();
        assert_eq!(m.correlation, None);
        assert_eq!(m.echo_density, None);
        assert_eq!(m.flatness, None);
        assert!(measure(&[[f32::NAN, 0.0]], 48_000).is_none());
    }

    #[test]
    fn exponentially_decaying_tone_has_measurable_decay() {
        let rate = 48_000;
        let response = (0..rate * 3)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let x =
                    ((std::f64::consts::TAU * 1500.0 * t).sin() * 10.0_f64.powf(-3.0 * t)) as f32;
                [x, x]
            })
            .collect::<Vec<_>>();
        let m = measure(&response, rate).unwrap();
        assert!((m.decay[1].rt60_seconds.unwrap() - 1.0).abs() < 0.05);
        assert!((m.spectral_peaks_hz[0] - 1500.0).abs() < 100.0);
        assert!(m.last_100ms_energy_ratio.unwrap() < 1e-12);
    }
}
