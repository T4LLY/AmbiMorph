//! Manual ER/Tail audition, prepared off the audio thread.
use reverb_ir::IrAsset;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ErTailConfig {
    /// Samples before this time are zeroed, not shifted forward.
    pub start_ms: u32,
    pub end_ms: u32,
    pub fade_ms: u32,
    /// Additional intentional delay before feeding the late FDN.
    pub tail_delay_ms: u32,
}

pub(crate) fn frames(ms: u32, rate: u32) -> Result<usize, String> {
    usize::try_from((u64::from(ms) * u64::from(rate)).div_ceil(1000))
        .map_err(|_| "Time range exceeds addressable frames".into())
}

impl ErTailConfig {
    pub(crate) fn validate(self) -> Result<(), String> {
        if self.end_ms <= self.start_ms
            || self.fade_ms == 0
            || self.fade_ms > self.end_ms - self.start_ms
        {
            return Err("Require start < end and 0 < fade <= end - start".into());
        }
        Ok(())
    }

    /// Crop the already converted IR, preserving its time origin. Work and
    /// allocation bounds are checked before this function is called.
    pub(crate) fn window(self, asset: &IrAsset, max_frames: usize) -> Result<IrAsset, String> {
        self.validate()?;
        let rate = asset.sample_rate();
        let start = frames(self.start_ms, rate)?;
        let end = frames(self.end_ms, rate)?;
        let fade = frames(self.fade_ms, rate)?;
        if end > asset.frames() || end > max_frames || start >= end || fade > end - start {
            return Err("ER window exceeds the selected IR or frame limit".into());
        }
        let channels = asset
            .channels()
            .iter()
            .map(|channel| {
                let mut out = channel[..end].to_vec();
                out[..start].fill(0.0);
                let offset = end - fade;
                for (i, value) in out[offset..].iter_mut().enumerate() {
                    let gain = (fade - i - 1) as f32 / fade as f32;
                    *value *= gain;
                }
                out
            })
            .collect();
        IrAsset::from_channels(rate, channels, max_frames).map_err(|e| format!("ER window: {e:?}"))
    }
}

#[derive(Debug, Default)]
pub(crate) struct TailDelay {
    buffer: Vec<[f32; 2]>,
    pos: usize,
}
impl TailDelay {
    pub(crate) fn prepare(samples: usize, bytes: usize) -> Result<Self, String> {
        if samples > bytes / std::mem::size_of::<[f32; 2]>() {
            return Err("FDN start delay exceeds remaining buffer budget".into());
        }
        let mut buffer = Vec::new();
        buffer
            .try_reserve_exact(samples)
            .map_err(|_| "FDN start delay allocation failed")?;
        buffer.resize(samples, [0.0; 2]);
        Ok(Self { buffer, pos: 0 })
    }
    pub(crate) fn tick(&mut self, input: [f32; 2]) -> [f32; 2] {
        if self.buffer.is_empty() {
            return input;
        }
        let old = std::mem::replace(&mut self.buffer[self.pos], input);
        self.pos = (self.pos + 1) % self.buffer.len();
        old
    }
    pub(crate) fn reset(&mut self) {
        self.buffer.fill([0.0; 2]);
        self.pos = 0;
    }
    pub(crate) fn buffer_bytes(&self) -> usize {
        self.buffer.capacity() * std::mem::size_of::<[f32; 2]>()
    }
}
