use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::Reverb;
use reverb_engine::preview::preview_config;
use reverb_parameters::{DelayLines, DiffusionEngine};

#[test]
fn all_nine_have_tail_and_exponential_flat_decay() {
    for lines in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
        for diffusion in [
            DiffusionEngine::Matrix,
            DiffusionEngine::AllPass,
            DiffusionEngine::Scattering,
        ] {
            let rate = 48_000.0;
            let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
            let mut config = preview_config(spec, lines, diffusion).unwrap();
            // Late output is read before the per-line decay. Isolate a line
            // so its final main delay can be excluded from the expected loss.
            let final_delay = config.network.lengths.samples()[0] as f64;
            config.network.spatial.output.fill([0.0; 2]);
            config.network.spatial.output[0] = [1.0, 0.0];
            let mut slow = Reverb::prepare(spec, &config, 100.0).unwrap();
            config.network.decay.seconds = 1.5;
            let mut fast = Reverb::prepare(spec, &config, 100.0).unwrap();
            let mut energy = 0.0_f64;
            let mut error = 0.0_f64;
            let mut expected_energy = 0.0_f64;
            for i in 0..48_000 {
                let x = if i == 0 { 1.0 } else { 0.0 };
                let a = slow.process_frame(x, 0.0);
                let b = fast.process_frame(x, 0.0);
                let scale = 10.0_f64.powf(
                    -3.0 * (f64::from(i) - final_delay) / f64::from(rate) * (1.0 / 1.5 - 1.0 / 3.0),
                );
                for (av, bv) in a.into_iter().zip(b) {
                    assert!(av.is_finite() && bv.is_finite());
                    energy += f64::from(av).powi(2);
                    let expected = f64::from(av) * scale;
                    error += (f64::from(bv) - expected).powi(2);
                    expected_energy += expected.powi(2);
                }
            }
            assert!(energy > 0.001);
            assert!(
                error / expected_energy < 1e-5,
                "{lines:?} {diffusion:?}: {error}"
            );
            assert!(!slow.faulted() && !fast.faulted());
        }
    }
}

#[test]
fn dry_path_and_reset_are_independent_of_wet() {
    for layout in [BusLayout::MonoToStereo, BusLayout::StereoToStereo] {
        let spec = PrepareSpec::new(44_100.0, 32, layout).unwrap();
        let mut config = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
        config.pre_delay_ms = 120.0;
        config.input_gain_db = 12.0;
        let mut engine = Reverb::prepare(spec, &config, 0.0).unwrap();
        let right = if layout == BusLayout::MonoToStereo {
            0.25
        } else {
            -0.5
        };
        assert_eq!(engine.process_frame(0.25, -0.5), [0.25, right]);
        engine.set_mix(100.0);
        engine.reset();
        for _ in 0..10_000 {
            assert_eq!(engine.process_frame(0.0, 0.0), [0.0; 2]);
        }
    }
}

#[test]
fn stereo_inputs_have_different_transfer_responses() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let config = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let mut a = Reverb::prepare(spec, &config, 100.0).unwrap();
    let mut b = Reverb::prepare(spec, &config, 100.0).unwrap();
    let mut different = false;
    for i in 0..8000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        different |= a.process_frame(x, 0.0) != b.process_frame(0.0, x);
    }
    assert!(different);
}
