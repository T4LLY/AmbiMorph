//! Preallocated integer delays and deterministic control-side generation.
use reverb_parameters::DelayLines;

pub const MAX_LINES: usize = 16;

#[derive(Debug)]
pub(crate) struct Delay {
    data: Vec<f32>,
    pos: usize,
}

impl Delay {
    pub(crate) fn new(samples: usize) -> Self {
        assert!(samples > 0);
        Self {
            data: vec![0.0; samples],
            pos: 0,
        }
    }

    pub(crate) fn read(&self) -> f32 {
        self.data[self.pos]
    }

    pub(crate) fn write(&mut self, sample: f32) {
        self.data[self.pos] = sample;
        self.pos += 1;
        if self.pos == self.data.len() {
            self.pos = 0;
        }
    }

    pub(crate) fn tick(&mut self, sample: f32) -> f32 {
        let old = self.read();
        self.write(sample);
        old
    }

    pub(crate) fn reset(&mut self) {
        self.data.fill(0.0);
        self.pos = 0;
    }

    #[cfg(test)]
    pub(crate) fn energy(&self) -> f64 {
        self.data.iter().map(|&x| f64::from(x).powi(2)).sum()
    }
}

// SplitMix64, deterministic across platforms for a given integer seed.
#[derive(Clone, Debug)]
pub(crate) struct Random(pub(crate) u64);
impl Random {
    pub(crate) fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 40) as f32 / 16_777_216.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Distribution {
    Linear,
    Logarithmic,
}

/// Explicit experimental generator settings; no product defaults are implied.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DelayPlan {
    pub seed: u64,
    pub size: f32,
    pub center_ms: f32,
    pub spread: f32,
    pub regularity: f32,
    pub distribution: Distribution,
    /// Manual lengths in milliseconds, retained for inactive lines too.
    pub manual_ms: [Option<f32>; MAX_LINES],
    pub locked: [bool; MAX_LINES],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayError {
    InvalidSettings,
    InvalidLength,
    MissingLockedLength,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayLengths {
    samples: [usize; MAX_LINES],
    rate_bits: u32,
    count: DelayLines,
}

impl DelayLengths {
    pub fn new(rate: f32, count: DelayLines, ms: &[f32]) -> Result<Self, DelayError> {
        if !rate.is_finite() || !(44_100.0..=192_000.0).contains(&rate) || ms.len() != count.count()
        {
            return Err(DelayError::InvalidSettings);
        }
        let mut samples = [0; MAX_LINES];
        for (dst, &value) in samples.iter_mut().zip(ms) {
            if !value.is_finite() || !(1.0..=1000.0).contains(&value) {
                return Err(DelayError::InvalidLength);
            }
            *dst = (value * rate / 1000.0).round() as usize;
        }
        Ok(Self {
            samples,
            rate_bits: rate.to_bits(),
            count,
        })
    }

    pub fn samples(&self) -> &[usize] {
        &self.samples[..self.count.count()]
    }
    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.rate_bits)
    }
    pub fn count(&self) -> DelayLines {
        self.count
    }

    /// Diagnostic, not a proof of sound quality.
    pub fn diagnostics(&self) -> DelayDiagnostics {
        let mut common = 0;
        let mut duplicates = 0;
        for (i, &a) in self.samples().iter().enumerate() {
            common = gcd(common, a);
            duplicates += self.samples()[..i].iter().filter(|&&b| a == b).count();
        }
        DelayDiagnostics {
            common_period_samples: common,
            duplicate_pairs: duplicates,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayDiagnostics {
    pub common_period_samples: usize,
    pub duplicate_pairs: usize,
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl DelayPlan {
    pub const GENERATOR_VERSION: u32 = 1;

    /// Regeneration preserves locked absolute values. Unlocked manual values
    /// are only replaced on explicit regeneration, never by a count change.
    pub fn regenerate(&mut self, rate: f32, count: DelayLines) -> Result<DelayLengths, DelayError> {
        if !(0.1..=10.0).contains(&self.size)
            || !(1.0..=1000.0).contains(&self.center_ms)
            || !(0.0..=1.0).contains(&self.spread)
            || !(0.0..=1.0).contains(&self.regularity)
        {
            return Err(DelayError::InvalidSettings);
        }
        let mut next = self.manual_ms;
        let mut rng = Random(self.seed);
        let n = count.count();
        for (i, slot) in next.iter_mut().take(n).enumerate() {
            let jitter = rng.unit() - 0.5;
            if self.locked[i] {
                if slot.is_none() {
                    return Err(DelayError::MissingLockedLength);
                }
                continue;
            }
            let t = ((i as f32 + 0.5 + jitter * (1.0 - self.regularity)) / n as f32) * 2.0 - 1.0;
            let factor = match self.distribution {
                Distribution::Linear => 1.0 + t * self.spread * 0.9,
                Distribution::Logarithmic => 2.0_f32.powf(t * self.spread),
            };
            *slot = Some(self.center_ms * self.size * factor);
        }
        let result = lengths_from_slots(rate, count, &next)?;
        self.manual_ms = next;
        Ok(result)
    }

    pub fn lengths(&self, rate: f32, count: DelayLines) -> Result<DelayLengths, DelayError> {
        lengths_from_slots(rate, count, &self.manual_ms)
    }
}

fn lengths_from_slots(
    rate: f32,
    count: DelayLines,
    slots: &[Option<f32>; MAX_LINES],
) -> Result<DelayLengths, DelayError> {
    let mut ms = [0.0; MAX_LINES];
    for (dst, src) in ms.iter_mut().zip(slots).take(count.count()) {
        *dst = src.ok_or(DelayError::InvalidLength)?;
    }
    DelayLengths::new(rate, count, &ms[..count.count()])
}
