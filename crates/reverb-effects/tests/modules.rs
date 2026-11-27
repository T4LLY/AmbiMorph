use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::module::{GainEvidence, ModuleDefinition};
use reverb_effects::{Effect, FilterKind, HIGH_COST, LIGHTWEIGHT};

fn configurations() -> Vec<Effect> {
    let mut effects = vec![
        Effect::AllPass {
            samples: 23,
            coefficient: 0.6,
        },
        Effect::NestedAllPass {
            outer_samples: 29,
            inner_samples: 13,
            outer: 0.55,
            inner: -0.3,
        },
        Effect::Dispersion {
            sections: vec![(7, 0.5), (19, -0.4)],
        },
        Effect::VelvetDiffusion {
            taps: vec![(0, 0.4), (13, -0.4), (31, 0.3)],
        },
        Effect::Formant {
            first_hz: 550.0,
            second_hz: 1200.0,
            q: 3.0,
        },
        Effect::Phaser {
            stages: 4,
            center: 0.4,
            depth: 0.3,
            hz: 2.0,
        },
        Effect::DelayModulation {
            base_samples: 30.0,
            depth_samples: 10.0,
            hz: 200.0,
        },
        Effect::FrequencyShift {
            half_taps: 24,
            hz: 50.0,
        },
        Effect::RingModulation { hz: 30.0 },
        Effect::Saturation { drive: 1.5 },
        Effect::EnvelopeGate {
            threshold: 0.01,
            release: 0.99,
        },
        Effect::PitchShift {
            block: 128,
            ratio: 1.3,
        },
        Effect::Granular {
            block: 128,
            grain: 32,
            ratio: 0.8,
        },
        Effect::Reverse { block: 128 },
        Effect::SpectralShift {
            block: 128,
            bins: 3,
        },
        Effect::SpectralBlur {
            block: 128,
            radius: 3,
        },
        Effect::HarmonicResonance {
            block: 128,
            fundamental: 600.0,
            amount: 0.7,
        },
    ];
    for kind in [
        FilterKind::LowPass,
        FilterKind::HighPass,
        FilterKind::LowShelf,
        FilterKind::HighShelf,
        FilterKind::Bell,
        FilterKind::Notch,
        FilterKind::Resonator,
    ] {
        effects.push(Effect::Filter {
            kind,
            hz: 1300.0,
            q: 1.4,
            db: if matches!(
                kind,
                FilterKind::LowShelf | FilterKind::HighShelf | FilterKind::Bell
            ) {
                9.0
            } else {
                0.0
            },
        });
    }
    effects
}

#[test]
fn all_catalogue_prototypes_have_finite_bounded_outputs_and_reset() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let effects = configurations();
    let mut ids: Vec<_> = effects.iter().map(ModuleDefinition::id).collect();
    ids.sort_unstable();
    let mut expected: Vec<_> = LIGHTWEIGHT.iter().chain(HIGH_COST).copied().collect();
    expected.sort_unstable();
    assert_eq!(ids, expected);
    for effect in effects {
        let mut module = effect
            .prepare(spec)
            .unwrap_or_else(|e| panic!("{}: {e:?}", effect.id()));
        let bound = match module.info().gain_evidence {
            GainEvidence::FixedLinearL2 { upper_bound }
            | GainEvidence::TimeVaryingL2 { upper_bound } => upper_bound,
            GainEvidence::SampleContractive => 1.0,
            _ => panic!("missing evidence for {}", effect.id()),
        };
        let input: Vec<f32> = (0..8192)
            .map(|i| {
                if i < 4096 {
                    (i as f32 * 0.127).sin() * 0.2 + (i as f32 * 0.471).cos() * 0.1
                } else {
                    0.0
                }
            })
            .collect();
        let output: Vec<_> = input.iter().map(|&x| module.process(x)).collect();
        assert!(output.iter().all(|v| v.is_finite()), "{}", effect.id());
        assert!(output.iter().any(|v| v.abs() > 1e-6), "{}", effect.id());
        let energy = |x: &[f32]| x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        assert!(
            energy(&output) <= energy(&input) * f64::from(bound).powi(2) * 1.002,
            "{}",
            effect.id()
        );
        module.reset();
        let repeated: Vec<_> = input.iter().map(|&x| module.process(x)).collect();
        assert_eq!(output, repeated, "{}", effect.id());
    }
}

#[test]
fn reverse_has_declared_delay_and_reverses_a_block() {
    let spec = PrepareSpec::new(48_000.0, 16, BusLayout::StereoToStereo).unwrap();
    let mut effect = Effect::Reverse { block: 16 }.prepare(spec).unwrap();
    assert_eq!(effect.info().internal_delay_samples, 16);
    for i in 0..16 {
        assert_eq!(effect.process(i as f32), 0.0);
    }
    for i in (0..16).rev() {
        assert_eq!(effect.process(0.0), i as f32);
    }
}

#[test]
fn zero_bin_shift_is_delayed_identity() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut effect = Effect::SpectralShift {
        block: 128,
        bins: 0,
    }
    .prepare(spec)
    .unwrap();
    let x: Vec<_> = (0..128).map(|i| (i as f32 * 0.29).sin()).collect();
    for &v in &x {
        assert_eq!(effect.process(v), 0.0);
    }
    for &v in &x {
        assert!((effect.process(0.0) - v).abs() < 1e-4);
    }
}
