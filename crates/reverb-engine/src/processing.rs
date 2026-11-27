use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_parameters::{DEFAULT_SMOOTHING_MS, ScalarId};

/// Phase 1 dry-path smoke engine, not a reverb. All state is inline.
#[derive(Debug)]
pub struct PassThrough {
    layout: BusLayout,
    sample_rate: f32,
    current_gain: f32,
    target_gain: f32,
    increment: f32,
    remaining: u32,
    gain_db: f32,
}

impl PassThrough {
    pub fn new(spec: PrepareSpec) -> Self {
        Self {
            layout: spec.layout(),
            sample_rate: spec.sample_rate(),
            current_gain: 1.0,
            target_gain: 1.0,
            increment: 0.0,
            remaining: 0,
            gain_db: 0.0,
        }
    }

    pub fn set_output_gain_db(&mut self, value: f32) {
        if value == self.gain_db
            || ScalarId::OutputGain
                .spec()
                .validate(value, self.sample_rate)
                .is_err()
        {
            return;
        }
        self.gain_db = value;
        self.target_gain = 10.0_f32.powf(value / 20.0);
        self.remaining = (self.sample_rate * DEFAULT_SMOOTHING_MS / 1000.0).round() as u32;
        self.increment = (self.target_gain - self.current_gain) / self.remaining as f32;
    }

    pub fn reset(&mut self) {
        self.current_gain = self.target_gain;
        self.increment = 0.0;
        self.remaining = 0;
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> [f32; 2] {
        if self.remaining > 0 {
            self.current_gain += self.increment;
            self.remaining -= 1;
            if self.remaining == 0 {
                self.current_gain = self.target_gain;
            }
        }
        let right = match self.layout {
            BusLayout::MonoToStereo => left,
            BusLayout::StereoToStereo => right,
        };
        [left * self.current_gain, right * self.current_gain]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_preserves_stereo_and_duplicates_mono() {
        let mut stereo = PassThrough::new(
            PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap(),
        );
        let mut mono = PassThrough::new(
            PrepareSpec::new(48_000.0, 128, BusLayout::MonoToStereo).unwrap(),
        );
        assert_eq!(stereo.process_frame(0.25, -0.5), [0.25, -0.5]);
        assert_eq!(mono.process_frame(0.25, -0.5), [0.25, 0.25]);
    }

    #[test]
    fn gain_reaches_target_and_ignores_nonfinite_values() {
        let mut engine = PassThrough::new(
            PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap(),
        );
        engine.set_output_gain_db(-20.0);
        let first = engine.process_frame(1.0, 1.0)[0];
        assert!(first < 1.0 && first > 0.1);
        for _ in 1..960 {
            engine.process_frame(1.0, 1.0);
        }
        assert!((engine.process_frame(1.0, 1.0)[0] - 0.1).abs() < 1e-6);
        engine.set_output_gain_db(f32::NAN);
        assert!((engine.process_frame(1.0, 1.0)[0] - 0.1).abs() < 1e-6);
    }
}
