use crate::{IrAsset, IrError};
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct WavLimits {
    pub max_file_bytes: usize,
    pub max_frames: usize,
}

pub fn load_wav(path: &Path, limits: WavLimits) -> Result<IrAsset, IrError> {
    let file = std::fs::File::open(path).map_err(|_| IrError::Io)?;
    let limit = u64::try_from(limits.max_file_bytes)
        .map_err(|_| IrError::ResourceLimit)?
        .checked_add(1)
        .ok_or(IrError::ResourceLimit)?;
    if file.metadata().map_err(|_| IrError::Io)?.len() >= limit {
        return Err(IrError::ResourceLimit);
    }
    let mut data = Vec::new();
    file.take(limit)
        .read_to_end(&mut data)
        .map_err(|_| IrError::Io)?;
    parse_wav(&data, limits)
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Candidate RIFF/WAVE decoder: PCM 8/16/24/32 and IEEE float32, including
/// extensible PCM/float GUIDs with matching valid/container bits. RF64,
/// compressed formats and ambiguous channel counts are rejected explicitly.
pub fn parse_wav(bytes: &[u8], limits: WavLimits) -> Result<IrAsset, IrError> {
    if bytes.len() > limits.max_file_bytes {
        return Err(IrError::ResourceLimit);
    }
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(IrError::InvalidFormat);
    }
    let end = (u32_at(bytes, 4) as usize)
        .checked_add(8)
        .ok_or(IrError::InvalidFormat)?;
    if end != bytes.len() || end < 12 {
        return Err(IrError::InvalidFormat);
    }
    let mut offset = 12;
    let mut format = None;
    let mut data = None;
    while offset < end {
        if end - offset < 8 {
            return Err(IrError::InvalidFormat);
        }
        let size = u32_at(bytes, offset + 4) as usize;
        let start = offset + 8;
        let stop = start.checked_add(size).ok_or(IrError::InvalidFormat)?;
        let next = stop.checked_add(size % 2).ok_or(IrError::InvalidFormat)?;
        if next > end {
            return Err(IrError::InvalidFormat);
        }
        let target = match &bytes[offset..offset + 4] {
            b"fmt " => Some(&mut format),
            b"data" => Some(&mut data),
            _ => None,
        };
        if let Some(target) = target
            && target.replace(&bytes[start..stop]).is_some()
        {
            return Err(IrError::InvalidFormat);
        }
        offset = next;
    }
    let fmt = format.ok_or(IrError::InvalidFormat)?;
    let data = data.ok_or(IrError::InvalidFormat)?;
    if fmt.len() < 16 {
        return Err(IrError::InvalidFormat);
    }
    let mut encoding = u16_at(fmt, 0);
    let channels = usize::from(u16_at(fmt, 2));
    let rate = u32_at(fmt, 4);
    let bits = u16_at(fmt, 14);
    if encoding == 0xfffe {
        if fmt.len() < 40 || u16_at(fmt, 16) < 22 || usize::from(u16_at(fmt, 16)) + 18 > fmt.len() {
            return Err(IrError::InvalidFormat);
        }
        if u16_at(fmt, 18) != bits
            || fmt[26..40] != [0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113]
        {
            return Err(IrError::UnsupportedFormat);
        }
        encoding = u16_at(fmt, 24);
    }
    if !matches!((encoding, bits), (1, 8 | 16 | 24 | 32) | (3, 32))
        || !matches!(channels, 1 | 2 | 4)
    {
        return Err(IrError::UnsupportedFormat);
    }
    if rate == 0 {
        return Err(IrError::InvalidRate);
    }
    let sample_bytes = usize::from(bits / 8);
    let frame_bytes = channels * sample_bytes;
    if usize::from(u16_at(fmt, 12)) != frame_bytes
        || u64::from(u32_at(fmt, 8)) != u64::from(rate) * frame_bytes as u64
        || !data.len().is_multiple_of(frame_bytes)
    {
        return Err(IrError::InvalidFormat);
    }
    let frames = data.len() / frame_bytes;
    if frames == 0 {
        return Err(IrError::InvalidFormat);
    }
    if frames > limits.max_frames {
        return Err(IrError::ResourceLimit);
    }
    let mut output = (0..channels)
        .map(|_| Vec::with_capacity(frames))
        .collect::<Vec<_>>();
    for frame in data.chunks_exact(frame_bytes) {
        for (channel, sample) in output.iter_mut().zip(frame.chunks_exact(sample_bytes)) {
            let x = match (encoding, bits) {
                (1, 8) => (f32::from(sample[0]) - 128.0) / 128.0,
                (1, 16) => f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 32768.0,
                (1, 24) => {
                    (i32::from_le_bytes([0, sample[0], sample[1], sample[2]]) >> 8) as f32
                        / 8_388_608.0
                }
                (1, 32) => {
                    i32::from_le_bytes(sample.try_into().map_err(|_| IrError::InvalidFormat)?)
                        as f32
                        / 2_147_483_648.0
                }
                (3, 32) => {
                    f32::from_le_bytes(sample.try_into().map_err(|_| IrError::InvalidFormat)?)
                }
                _ => return Err(IrError::UnsupportedFormat),
            };
            if !x.is_finite() {
                return Err(IrError::NonFinite);
            }
            channel.push(x);
        }
    }
    IrAsset::from_channels(rate, output, limits.max_frames)
}
