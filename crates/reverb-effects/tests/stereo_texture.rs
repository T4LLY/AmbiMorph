use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::module::ModuleDefinition;
use reverb_effects::{Effect, StereoEffect, Texture};

#[test]
fn stereo_textures_couple_channels_and_reset() {
    let textures = [
        Texture::Spatial {
            rate_hz: 0.7,
            depth: 0.8,
        },
        Texture::Cross {
            smear_ms: 100.0,
            diffusion: 0.65,
            coupling: 0.8,
        },
        Texture::DualTank {
            short_s: 1.8,
            long_s: 6.5,
            size: 1.0,
            balance: 0.65,
        },
    ];
    for rate in [44_100.0, 48_000.0, 192_000.0] {
        let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
        for texture in textures {
            let fx = Effect::Texture(texture);
            assert!(fx.requires_stereo());
            assert!(fx.external_only());
            assert!(fx.prepare(spec).is_err());
            let mut processor = StereoEffect::prepare(&fx, spec).unwrap();
            let n = (rate * 0.5) as usize;
            let input = |i: usize| {
                [
                    if i < n / 4 {
                        (i as f32 * 0.047).sin() * 0.2
                    } else {
                        0.0
                    },
                    0.0,
                ]
            };
            let output = (0..n)
                .map(|i| processor.process(input(i)))
                .collect::<Vec<_>>();
            assert!(
                output.iter().flatten().all(|v| v.is_finite()),
                "{}",
                fx.id()
            );
            assert!(output.iter().any(|v| v[1].abs() > 1e-5), "{}", fx.id());
            processor.reset();
            for (i, expected) in output.into_iter().enumerate() {
                assert_eq!(processor.process(input(i)), expected, "{}", fx.id());
            }
        }
    }
}

#[test]
fn drift_at_zero_depth_is_identity_and_invalid_parameters_fail() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut drift = StereoEffect::prepare(
        &Effect::Texture(Texture::Spatial {
            rate_hz: 0.3,
            depth: 0.0,
        }),
        spec,
    )
    .unwrap();
    for _ in 0..1024 {
        assert_eq!(drift.process([0.4, -0.2]), [0.4, -0.2]);
    }
    assert!(
        StereoEffect::prepare(
            &Effect::Texture(Texture::Spatial {
                rate_hz: f32::NAN,
                depth: 1.0
            }),
            spec
        )
        .is_err()
    );
    assert!(
        StereoEffect::prepare(
            &Effect::Texture(Texture::DualTank {
                short_s: 6.0,
                long_s: 2.0,
                size: 1.0,
                balance: 0.5
            }),
            spec
        )
        .is_err()
    );
}

#[test]
fn cross_diffusion_zero_coupling_does_not_leak_channels() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut cross = StereoEffect::prepare(
        &Effect::Texture(Texture::Cross {
            smear_ms: 100.0,
            diffusion: 0.65,
            coupling: 0.0,
        }),
        spec,
    )
    .unwrap();
    for i in 0..48_000 {
        assert_eq!(cross.process([if i == 0 { 1.0 } else { 0.0 }, 0.0])[1], 0.0);
    }
}
