use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::wet::{WetConfig, WetError, WetPath};
use reverb_parameters::{DEFAULT_SMOOTHING_MS, ScalarId};

use crate::PassThrough;

/// Fixed prepared reverb. Parameterized construction is independent of host
/// and GUI. No callback-time allocation or graph replacement.
#[derive(Debug)]
pub struct Reverb {
    wet: WetPath,
    output: PassThrough,
    layout: BusLayout,
    rate: f32,
    mix: f32,
    mix_target: f32,
    mix_step: f32,
    mix_remaining: u32,
}

impl Reverb {
    pub fn prepare(
        spec: PrepareSpec,
        config: &WetConfig,
        mix_percent: f32,
    ) -> Result<Self, WetError> {
        if ScalarId::Mix
            .spec()
            .validate(mix_percent, spec.sample_rate())
            .is_err()
        {
            return Err(WetError::InvalidParameter);
        }
        let output_spec = PrepareSpec::new(
            spec.sample_rate(),
            spec.max_block_size(),
            BusLayout::StereoToStereo,
        )
        .map_err(|_| WetError::InvalidParameter)?;
        Ok(Self {
            wet: WetPath::prepare(spec, config)?,
            output: PassThrough::new(output_spec),
            layout: spec.layout(),
            rate: spec.sample_rate(),
            mix: mix_percent / 100.0,
            mix_target: mix_percent / 100.0,
            mix_step: 0.0,
            mix_remaining: 0,
        })
    }

    pub fn set_output_gain_db(&mut self, db: f32) {
        self.output.set_output_gain_db(db);
    }

    pub fn set_mix(&mut self, percent: f32) {
        if ScalarId::Mix.spec().validate(percent, self.rate).is_err()
            || percent / 100.0 == self.mix_target
        {
            return;
        }
        self.mix_target = percent / 100.0;
        self.mix_remaining = (self.rate * DEFAULT_SMOOTHING_MS / 1000.0).round() as u32;
        self.mix_step = (self.mix_target - self.mix) / self.mix_remaining as f32;
    }

    pub fn reset(&mut self) {
        self.wet.reset();
        self.output.reset();
        self.mix = self.mix_target;
        self.mix_remaining = 0;
    }

    pub fn compensation(&self) -> f32 {
        self.wet.compensation()
    }
    pub fn faulted(&self) -> bool {
        self.wet.faulted()
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> [f32; 2] {
        let dry = [
            left,
            if self.layout == BusLayout::MonoToStereo {
                left
            } else {
                right
            },
        ]
        .map(|v| if v.is_finite() { v } else { 0.0 });
        // Keep wet state alive when mix is zero; mix automation must not
        // silently reset an existing tail.
        let wet = self.wet.process(dry);
        if self.mix_remaining > 0 {
            self.mix_remaining -= 1;
            self.mix += self.mix_step;
            if self.mix_remaining == 0 {
                self.mix = self.mix_target;
            }
        }
        let [l, r] = if self.mix == 0.0 {
            dry
        } else if self.mix == 1.0 {
            wet
        } else {
            [
                dry[0] * (1.0 - self.mix) + wet[0] * self.mix,
                dry[1] * (1.0 - self.mix) + wet[1] * self.mix,
            ]
        };
        self.output
            .process_frame(l, r)
            .map(|v| if v.is_finite() { v } else { 0.0 })
    }
}
