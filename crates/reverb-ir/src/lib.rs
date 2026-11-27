//! Offline IR acquisition. Raw assets remain separate from target-rate data.
pub mod offline;
mod resample;
mod wav;
pub use resample::ResampleGain;
pub use wav::{WavLimits, load_wav, parse_wav};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IrError {
    InvalidFormat,
    UnsupportedFormat,
    NonFinite,
    ResourceLimit,
    InvalidMapping,
    InvalidRate,
    Io,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "StoredAsset")]
pub struct IrAsset {
    rate: u32,
    channels: Vec<Vec<f32>>,
    content_id: u64,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredAsset {
    rate: u32,
    channels: Vec<Vec<f32>>,
    content_id: u64,
}

impl TryFrom<StoredAsset> for IrAsset {
    type Error = String;

    fn try_from(raw: StoredAsset) -> Result<Self, Self::Error> {
        let asset = Self::from_channels(raw.rate, raw.channels, usize::MAX)
            .map_err(|error| format!("Invalid stored IR: {error:?}"))?;
        if asset.content_id != raw.content_id {
            return Err("Stored IR content ID mismatch".into());
        }
        Ok(asset)
    }
}

impl PartialEq for IrAsset {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.content_id == other.content_id
                && self.rate == other.rate
                && self.channels == other.channels)
    }
}

impl IrAsset {
    pub fn from_channels(
        rate: u32,
        channels: Vec<Vec<f32>>,
        max_frames: usize,
    ) -> Result<Self, IrError> {
        if rate == 0 {
            return Err(IrError::InvalidRate);
        }
        if !matches!(channels.len(), 1 | 2 | 4) {
            return Err(IrError::UnsupportedFormat);
        }
        let frames = channels[0].len();
        if frames == 0 || channels.iter().any(|c| c.len() != frames) {
            return Err(IrError::InvalidFormat);
        }
        if frames > max_frames {
            return Err(IrError::ResourceLimit);
        }
        if channels.iter().flatten().any(|x| !x.is_finite()) {
            return Err(IrError::NonFinite);
        }
        // FNV-1a of canonical decoded data, not a cryptographic identity or
        // proof of asset equality. A durable asset registry is a later phase.
        let mut id = 0xcbf2_9ce4_8422_2325_u64;
        for byte in rate
            .to_le_bytes()
            .into_iter()
            .chain((channels.len() as u32).to_le_bytes())
            .chain((frames as u64).to_le_bytes())
            .chain(
                channels
                    .iter()
                    .flatten()
                    .flat_map(|x| x.to_bits().to_le_bytes()),
            )
        {
            id = (id ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        Ok(Self {
            rate,
            channels,
            content_id: id,
        })
    }
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }
    pub fn channels(&self) -> &[Vec<f32>] {
        &self.channels
    }
    pub fn frames(&self) -> usize {
        self.channels[0].len()
    }
    pub fn content_id(&self) -> u64 {
        self.content_id
    }
    /// Always resample from the original; caller supplies explicit limits and
    /// gain policy. The returned asset retains its own decoded content ID.
    pub fn resample(
        &self,
        rate: u32,
        radius: usize,
        max_frames: usize,
        gain: ResampleGain,
    ) -> Result<Self, IrError> {
        resample::resample(self, rate, radius, max_frames, gain)
    }
}

/// Explicit source channel indices. Duplicating mono is an explicit choice.
/// True stereo requires a four-channel source and a permutation of all four.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mapping {
    MonoToStereo {
        left: usize,
        right: usize,
    },
    Stereo {
        left: usize,
        right: usize,
    },
    TrueStereo {
        ll: usize,
        lr: usize,
        rl: usize,
        rr: usize,
    },
}
impl Mapping {
    pub fn paths(self, asset: &IrAsset) -> Result<[&[f32]; 4], IrError> {
        let get = |i: usize| {
            asset
                .channels
                .get(i)
                .map(Vec::as_slice)
                .ok_or(IrError::InvalidMapping)
        };
        match self {
            Self::MonoToStereo { left, right } => Ok([get(left)?, &[], get(right)?, &[]]),
            Self::Stereo { left, right } => Ok([get(left)?, &[], &[], get(right)?]),
            Self::TrueStereo { ll, lr, rl, rr } => {
                let mut indices = [ll, lr, rl, rr];
                indices.sort_unstable();
                if asset.channels.len() != 4 || indices != [0, 1, 2, 3] {
                    return Err(IrError::InvalidMapping);
                }
                Ok([get(ll)?, get(lr)?, get(rl)?, get(rr)?])
            }
        }
    }
}
