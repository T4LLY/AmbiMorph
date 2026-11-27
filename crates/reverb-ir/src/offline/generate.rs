use super::{Job, OfflineError, bands::Bank, work::finite};
use crate::IrAsset;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Reflection {
    pub delay_samples: f64,
    pub gain: f64,
}

/// Linear two-tap fractional delay (not a band-limited propagation model).
pub(crate) fn add_tap(data: &mut [f64], delay: f64, gain: f64) -> Result<(), OfflineError> {
    if !delay.is_finite() || delay < 0.0 || !gain.is_finite() {
        return Err(OfflineError::InvalidParameter);
    }
    if delay >= data.len() as f64 {
        return Ok(());
    }
    let index = delay.floor() as usize;
    let fraction = delay - index as f64;
    data[index] += gain * (1.0 - fraction);
    if let Some(next) = data.get_mut(index + 1) {
        *next += gain * fraction;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NoiseBand {
    pub rt60_seconds: f64,
    pub gain: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Procedural {
    pub rate: u32,
    pub frames: usize,
    pub seed: u64,
    pub band_edges_hz: Vec<f64>,
    pub bands: Vec<NoiseBand>,
    /// Each channel has independent noise and its own explicit early taps.
    pub reflections: Vec<Vec<Reflection>>,
    pub late_start: usize,
    pub attack_frames: usize,
}

struct Noise(u64);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 11) as f64 * (2.0 / 9_007_199_254_740_992.0) - 1.0
    }
}

/// Seeded noise with complementary frequency bands and exponential amplitude
/// envelopes. No implicit normalization or direct sound is added.
pub fn generate_procedural(
    config: &Procedural,
    job: &mut Job<'_>,
) -> Result<IrAsset, OfflineError> {
    let channels = config.reflections.len();
    job.frames(config.frames, channels)?;
    if config.bands.len() != config.band_edges_hz.len() + 1
        || config.late_start > config.frames
        || config
            .bands
            .iter()
            .any(|b| !b.rt60_seconds.is_finite() || b.rt60_seconds <= 0.0 || !b.gain.is_finite())
    {
        return Err(OfflineError::InvalidParameter);
    }
    let mut bank = Bank::new(config.rate, &config.band_edges_hz, job)?;
    let mut split = vec![0.0; config.bands.len()];
    let mut noise = Noise(config.seed);
    let mut result = Vec::with_capacity(channels);
    for taps in &config.reflections {
        bank.reset();
        let mut output = vec![0.0; config.frames];
        for tap in taps {
            job.step(1)?;
            add_tap(&mut output, tap.delay_samples, tap.gain)?;
        }
        for (i, value) in output[config.late_start..].iter_mut().enumerate() {
            job.step(config.bands.len() as u64)?;
            bank.split(noise.next(), &mut split);
            let t = i as f64 / f64::from(config.rate);
            let attack = if config.attack_frames == 0 {
                1.0
            } else {
                (i as f64 / config.attack_frames as f64).min(1.0)
            };
            let late: f64 = split
                .iter()
                .zip(&config.bands)
                .map(|(v, b)| v * b.gain * 10.0_f64.powf(-3.0 * t / b.rt60_seconds))
                .sum();
            *value += attack * late;
        }
        job.step(config.frames as u64)?;
        result.push(
            output
                .into_iter()
                .map(finite)
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    Ok(IrAsset::from_channels(
        config.rate,
        result,
        job.max_frames(),
    )?)
}
