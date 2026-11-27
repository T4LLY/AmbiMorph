#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BusLayout {
    MonoToStereo,
    #[default]
    StereoToStereo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioError {
    InvalidSampleRate,
    InvalidBlockSize,
}

#[derive(Clone, Copy, Debug)]
pub struct PrepareSpec {
    sample_rate: f32,
    max_block_size: usize,
    layout: BusLayout,
}

impl PrepareSpec {
    pub fn new(
        sample_rate: f32,
        max_block_size: usize,
        layout: BusLayout,
    ) -> Result<Self, AudioError> {
        if !sample_rate.is_finite() || !(44_100.0..=192_000.0).contains(&sample_rate) {
            return Err(AudioError::InvalidSampleRate);
        }
        if max_block_size == 0 {
            return Err(AudioError::InvalidBlockSize);
        }
        Ok(Self {
            sample_rate,
            max_block_size,
            layout,
        })
    }

    pub fn sample_rate(self) -> f32 {
        self.sample_rate
    }

    pub fn max_block_size(self) -> usize {
        self.max_block_size
    }

    pub fn layout(self) -> BusLayout {
        self.layout
    }
}
