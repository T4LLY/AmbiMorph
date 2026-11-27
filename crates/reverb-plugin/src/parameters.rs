use nice_plug::prelude::*;
use reverb_parameters::ScalarId;

#[derive(Params)]
pub struct HostParameters {
    #[id = "output_gain"]
    pub output_gain: FloatParam,
}

impl Default for HostParameters {
    fn default() -> Self {
        let spec = ScalarId::OutputGain.spec();
        Self {
            output_gain: FloatParam::new(
                spec.name,
                spec.default.expect("output gain has an approved default"),
                FloatRange::Linear {
                    min: spec.min,
                    max: spec.max,
                },
            )
            .with_unit(" dB"),
        }
    }
}
