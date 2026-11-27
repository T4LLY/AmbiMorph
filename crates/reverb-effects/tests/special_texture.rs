use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::module::ModuleDefinition;
use reverb_effects::{Effect, Texture};

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}

#[test]
fn drift_zero_depth_is_delayed_identity() {
    let mut fx = Effect::Texture(Texture::SlowDrift {
        depth_hz: 0.0,
        rate_hz: 0.2,
    })
    .prepare(spec())
    .unwrap();
    let delay = fx.info().internal_delay_samples;
    assert!(delay > 0);
    for i in 0..delay + 2 {
        assert_eq!(
            fx.process(if i == 0 { 0.5 } else { 0.0 }),
            if i == delay { 0.5 } else { 0.0 }
        );
    }
}

#[test]
fn swell_softens_onset_and_recovers_during_sustained_input() {
    let mut fx = Effect::Texture(Texture::Swell {
        rise_ms: 100.0,
        release_ms: 100.0,
        amount: 1.0,
    })
    .prepare(spec())
    .unwrap();
    assert!(fx.process(0.5) < 0.001);
    let mut last = 0.0;
    for _ in 0..48_000 {
        last = fx.process(0.5);
    }
    assert!(last > 0.48);
    fx.reset();
    assert!(fx.process(0.5) < 0.001);
}

#[test]
fn infinite_texture_unity_sustains_and_remains_bounded() {
    let mut fx = Effect::Texture(Texture::Infinite {
        size_ms: 80.0,
        sustain: 1.0,
        injection: 0.4,
    })
    .prepare(spec())
    .unwrap();
    let mut tail_energy = 0.0;
    for i in 0..240_000 {
        let y = fx.process(if i == 0 { 0.5 } else { 0.0 });
        if i >= 192_000 {
            tail_energy += y * y;
        }
    }
    assert!(tail_energy > 1e-8);
    for _ in 0..96_000 {
        assert!(fx.process(10.0).abs() <= 1.0);
    }
    fx.reset();
    assert!((0..48_000).all(|_| fx.process(0.0) == 0.0));
}

#[test]
fn resonance_has_a_decaying_harmonic_tail() {
    let mut fx = Effect::Texture(Texture::Resonance {
        fundamental_hz: 440.0,
        decay_s: 1.0,
        amount: 1.0,
        harmonics: 1,
    })
    .prepare(spec())
    .unwrap();
    fx.process(1.0);
    let mut energy = [0.0_f64; 2];
    for i in 0..96_000 {
        let y = fx.process(0.0);
        energy[i / 48_000] += f64::from(y).powi(2);
    }
    assert!(energy[0] > 0.0);
    assert!(energy[1] < energy[0] * 0.00001);
}
