use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::chain::{ModuleSlot, PreparedChain};
use reverb_core::module::{GainEvidence, ModuleDefinition};
use reverb_effects::{Effect, StereoEffect, Texture, trial_effect};

#[test]
fn cloud_bloom_and_velvet_decorrelate_without_erasing_mono() {
    for rate in [44_100.0, 48_000.0, 192_000.0] {
        let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
        for id in ["cloud_diffuser", "bloom", "dark_velvet"] {
            let fx = trial_effect(id).unwrap();
            let mut processor = StereoEffect::prepare(&fx, spec).unwrap();
            let frames = (rate * 1.5) as usize;
            let output = (0..frames)
                .map(|i| processor.process(if i == 0 { [0.25; 2] } else { [0.0; 2] }))
                .collect::<Vec<_>>();
            let energy = output
                .iter()
                .flatten()
                .map(|&x| f64::from(x).powi(2))
                .sum::<f64>();
            let mono = output
                .iter()
                .map(|&[l, r]| f64::from(l + r).powi(2) * 0.5)
                .sum::<f64>();
            assert!(energy.is_finite() && energy > 0.0, "{id}");
            assert!(mono > 0.0, "{id} erased mono");
            assert!(
                output.iter().any(|&[l, r]| (l - r).abs() > 1e-5),
                "{id} remains dual mono"
            );
            processor.reset();
            for (i, expected) in output.into_iter().enumerate() {
                assert_eq!(
                    processor.process(if i == 0 { [0.25; 2] } else { [0.0; 2] }),
                    expected
                );
            }
        }
    }
}

#[test]
fn organic_and_granular_have_independent_deterministic_channels() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    for id in ["organic_modulation", "granular_cloud", "reverse_cloud"] {
        let mut fx = StereoEffect::prepare(&trial_effect(id).unwrap(), spec).unwrap();
        let input = |i: usize| [(i as f32 * 0.12).sin() * 0.25; 2];
        let output = (0..48_000)
            .map(|i| fx.process(input(i)))
            .collect::<Vec<_>>();
        assert!(output.iter().flatten().all(|x| x.is_finite()));
        assert!(output.iter().any(|&[l, r]| (l - r).abs() > 1e-4), "{id}");
        fx.reset();
        for (i, expected) in output.into_iter().enumerate() {
            assert_eq!(fx.process(input(i)), expected);
        }
    }
}

#[test]
fn bloom_rise_changes_energy_arrival_without_triggers() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let centroid = |rise_ms| {
        let mut fx = Effect::Texture(Texture::Bloom {
            rise_ms,
            density: 96,
        })
        .prepare(spec)
        .unwrap();
        let (mut energy, mut moment) = (0.0, 0.0);
        for i in 0..48_000 {
            let e = f64::from(fx.process(if i == 0 { 1.0 } else { 0.0 })).powi(2);
            energy += e;
            moment += e * f64::from(i);
        }
        assert!((energy - 1.0).abs() < 1e-5);
        moment / energy
    };
    assert!(centroid(300.0) > centroid(50.0) * 4.0);
}

#[test]
fn frequency_shift_bound_and_partial_mix_compensation() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let effect = Effect::FrequencyShift {
        half_taps: 24,
        hz: 0.5,
    };
    let mut processor = effect.prepare(spec).unwrap();
    let GainEvidence::TimeVaryingL2 { upper_bound } = processor.info().gain_evidence else {
        panic!("missing bound")
    };
    let mut input_energy = 0.0;
    let mut output_energy = 0.0;
    for i in 0..96_000 {
        let x = if i < 90_000 {
            (i as f32 * 0.13).sin() * 0.25
        } else {
            0.0
        };
        input_energy += f64::from(x).powi(2);
        output_energy += f64::from(processor.process(x)).powi(2);
    }
    assert!(output_energy <= input_energy * f64::from(upper_bound).powi(2) * 1.001);
    let chain = PreparedChain::prepare(
        spec,
        &[ModuleSlot {
            definition: &effect,
            mix: 0.25,
            bypass: false,
        }],
        0.5,
        false,
    )
    .unwrap();
    let gain = (1.0 - 1e-6) / upper_bound;
    assert!((chain.compensation() - (0.5 + 0.5 * (0.75 + 0.25 * gain))).abs() < 1e-6);
}

#[test]
fn unity_granular_read_reconstructs_delayed_signal() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut processor = Effect::Texture(Texture::Granular {
        grain_ms: 80.0,
        jitter_ms: 0.0,
        cents: 0.0,
        voices: 8,
    })
    .prepare(spec)
    .unwrap();
    let delay = 3842;
    let input = |i: usize| (i as f32 * 0.65).sin() * 0.25;
    for i in 0..48_000 {
        let y = processor.process(input(i));
        let expected = if i < delay { 0.0 } else { input(i - delay) };
        assert!((y - expected).abs() < 1e-6);
    }
}

#[test]
fn multitap_unit_impulse_energy_at_all_supported_rates() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
        let mut fx = trial_effect("multi_tap_smear")
            .unwrap()
            .prepare(spec)
            .unwrap();
        let mut energy = 0.0_f64;
        for i in 0..(rate * 0.3) as usize {
            let y = fx.process(if i == 0 { 1.0 } else { 0.0 });
            energy += f64::from(y).powi(2);
        }
        assert!((energy - 1.0).abs() < 1e-5, "{rate}: {energy}");
    }
}

#[test]
fn grain_gain_is_bounded_for_coherent_input() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    for id in [
        "organic_modulation",
        "granular_cloud",
        "harmonic_halo",
        "reverse_cloud",
        "temporal_stretch",
    ] {
        let mut fx = trial_effect(id).unwrap().prepare(spec).unwrap();
        for i in 0..96_000 {
            let y = fx.process(0.25);
            assert!(y.is_finite() && y.abs() <= 0.5 + 1e-6, "{id}: {y}");
            if i > 72_000 {
                assert!(y >= 0.25 - 1e-6, "{id}: {y}");
            }
        }
    }
}

#[test]
fn grain_gain_is_bounded_for_bipolar_steps() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
        for id in ["granular_cloud", "harmonic_halo", "reverse_cloud"] {
            let mut fx = trial_effect(id).unwrap().prepare(spec).unwrap();
            let period = (rate * 0.1) as usize;
            for i in 0..rate as usize {
                let x = if (i / period).is_multiple_of(2) {
                    0.25
                } else {
                    -0.25
                };
                let y = fx.process(x);
                assert!(y.is_finite() && y.abs() <= 0.5 + 1e-6, "{id}/{rate}: {y}");
            }
        }
    }
}

#[test]
fn unity_temporal_stretch_preserves_delayed_input() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut fx = Effect::Texture(Texture::Stretch {
        grain_ms: 80.0,
        factor: 1.0,
        voices: 8,
    })
    .prepare(spec)
    .unwrap();
    let input = |i: usize| (i as f32 * 0.13).sin() * 0.25;
    for i in 0..48_000 {
        let actual = fx.process(input(i));
        let expected = if i == 0 { 0.0 } else { input(i - 1) };
        assert!((actual - expected).abs() < 1e-6);
    }
}

#[test]
fn spectral_stagger_has_deterministic_stereo_reset_and_equal_reported_delay() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let effect = Effect::Texture(Texture::Spectral {
        block: 1024,
        radius: 4,
        persistence: 0.75,
    });
    let mut fx = StereoEffect::prepare(&effect, spec).unwrap();
    assert_eq!(fx.info().internal_delay_samples, 1024);
    let input = |i: usize| {
        if i < 4096 {
            [(i as f32 * 0.13).sin() * 0.25; 2]
        } else {
            [0.0; 2]
        }
    };
    let first = (0..16_384)
        .map(|i| fx.process(input(i)))
        .collect::<Vec<_>>();
    assert!(first.iter().flatten().all(|x| x.is_finite()));
    assert!(first.iter().any(|&[l, r]| (l - r).abs() > 1e-5));
    fx.reset();
    for (i, expected) in first.into_iter().enumerate() {
        assert_eq!(fx.process(input(i)), expected);
    }
}
