use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::module::{GainEvidence, ModuleDefinition};
use reverb_effects::{Effect, TEXTURE_IDS, Texture};

#[test]
fn textures_have_finite_nontrivial_output_and_repeatable_reset() {
    let textures = [
        Texture::Cloud {
            smear_ms: 100.0,
            stages: 6,
            diffusion: 0.7,
        },
        Texture::Bloom {
            rise_ms: 100.0,
            density: 64,
        },
        Texture::Organic {
            depth_ms: 2.0,
            rate_hz: 0.3,
            voices: 4,
        },
        Texture::DarkVelvet {
            smear_ms: 100.0,
            density: 64,
            color_hz: 2800.0,
        },
        Texture::MultiTap {
            smear_ms: 100.0,
            density: 48,
        },
        Texture::Multiband {
            smear_ms: 100.0,
            crossover_hz: 1200.0,
            high_ratio: 0.5,
        },
        Texture::Granular {
            grain_ms: 80.0,
            jitter_ms: 40.0,
            cents: 15.0,
            voices: 8,
        },
        Texture::Spectral {
            block: 1024,
            radius: 4,
            persistence: 0.75,
        },
        Texture::Halo {
            grain_ms: 80.0,
            cents: 12.0,
            voices: 4,
        },
        Texture::Reverse {
            grain_ms: 80.0,
            jitter_ms: 30.0,
            voices: 6,
        },
        Texture::Body {
            drive: 2.0,
            color_hz: 1000.0,
        },
        Texture::Softener {
            attack_ms: 3.0,
            amount: 0.6,
        },
        Texture::Stretch {
            grain_ms: 80.0,
            factor: 2.5,
            voices: 8,
        },
        Texture::SlowDrift {
            depth_hz: 1.2,
            rate_hz: 0.18,
        },
        Texture::Resonance {
            fundamental_hz: 220.0,
            decay_s: 0.7,
            amount: 0.7,
            harmonics: 8,
        },
        Texture::Swell {
            rise_ms: 180.0,
            release_ms: 120.0,
            amount: 0.85,
        },
        Texture::Infinite {
            size_ms: 120.0,
            sustain: 0.995,
            injection: 0.35,
        },
    ];
    assert_eq!(textures.len() + 3, TEXTURE_IDS.len());
    for rate in [44_100.0, 48_000.0, 192_000.0] {
        let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
        let mono_ids = TEXTURE_IDS
            .iter()
            .copied()
            .filter(|id| !matches!(*id, "spatial_drift" | "cross_diffusion" | "dual_tank"));
        for (texture, id) in textures.into_iter().zip(mono_ids) {
            let effect = Effect::Texture(texture);
            assert_eq!(effect.id(), id);
            assert!(effect.external_only());
            let mut processor = effect.prepare(spec).unwrap();
            assert_eq!(processor.info().gain_evidence, GainEvidence::Unverified);
            let n = (rate * 0.6) as usize;
            let input = |i: usize| {
                if i < n / 4 {
                    (i as f32 * 0.047).sin() * 0.2 + if i == 0 { 0.5 } else { 0.0 }
                } else {
                    0.0
                }
            };
            let first: Vec<_> = (0..n).map(|i| processor.process(input(i))).collect();
            assert!(first.iter().all(|x| x.is_finite()), "{id}");
            assert!(first.iter().any(|x| x.abs() > 1e-5), "{id}");
            assert!(
                first
                    .iter()
                    .enumerate()
                    .any(|(i, &x)| (x - input(i)).abs() > 1e-5),
                "{id}"
            );
            processor.reset();
            for (i, expected) in first.into_iter().enumerate() {
                assert_eq!(processor.process(input(i)), expected, "{id}");
            }
        }
    }
}

#[test]
fn slow_modulation_bound_is_not_buffer_length_dependent() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let effect = Effect::DelayModulation {
        base_samples: 160.0,
        depth_samples: 96.0,
        hz: 0.3,
    };
    let mut processor = effect.prepare(spec).unwrap();
    let GainEvidence::TimeVaryingL2 { upper_bound } = processor.info().gain_evidence else {
        panic!("missing bound");
    };
    assert!(upper_bound < 1.02);
    let mut input_energy = 0.0_f64;
    let mut output_energy = 0.0_f64;
    for i in 0..200_000 {
        let x = if i < 180_000 {
            (i as f32 * 0.183).sin() * 0.4
        } else {
            0.0
        };
        input_energy += f64::from(x).powi(2);
        output_energy += f64::from(processor.process(x)).powi(2);
    }
    assert!(output_energy <= input_energy * f64::from(upper_bound).powi(2) * 1.001);
}
