pub mod quality;

use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::PassThrough;

/// Offline impulse smoke test; not an RT60 or reverb-quality measurement.
pub fn dry_impulse(sample_rate: f32, frames: usize, layout: BusLayout) -> Vec<[f32; 2]> {
    let spec =
        PrepareSpec::new(sample_rate, frames.max(1), layout).expect("valid test configuration");
    let mut engine = PassThrough::new(spec);
    (0..frames)
        .map(|i| engine.process_frame(if i == 0 { 1.0 } else { 0.0 }, 0.0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_impulses_have_no_extra_latency_or_tail() {
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            for frames in [32, 64, 128, 256, 512, 1024] {
                for layout in [BusLayout::MonoToStereo, BusLayout::StereoToStereo] {
                    let ir = dry_impulse(rate, frames, layout);
                    let expected = if layout == BusLayout::MonoToStereo {
                        [1.0, 1.0]
                    } else {
                        [1.0, 0.0]
                    };
                    assert_eq!(ir[0], expected);
                    assert!(ir[1..].iter().all(|&frame| frame == [0.0, 0.0]));
                }
            }
        }
    }
}
