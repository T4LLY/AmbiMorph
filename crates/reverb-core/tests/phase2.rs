use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::decay::{DecayCurve, DecayPoint, Shape};
use reverb_core::delay::{DelayLengths, DelayPlan, Distribution, MAX_LINES};
use reverb_core::diffusion::DiffusionConfig;
use reverb_core::modulation::{Source, Waveform};
use reverb_core::network::{Network, NetworkConfig};
use reverb_core::reflections::{ReflectionConfig, Tap, first_order_images, multi_taps};
use reverb_core::spatial::SpatialConfig;
use reverb_core::temporal::{InputDiffusionConfig, TemporalConfig};
use reverb_core::wet::{WetConfig, WetPath};
use reverb_parameters::DelayLines;

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}

fn config() -> NetworkConfig {
    NetworkConfig {
        lengths: DelayLengths::new(48_000.0, DelayLines::Four, &[11.0, 17.0, 23.0, 31.0]).unwrap(),
        diffusion: DiffusionConfig::Matrix,
        decay: DecayCurve::flat(3.0),
        spatial: SpatialConfig::seeded(1, 1.0),
    }
}

#[test]
fn deterministic_generation_and_lock_with_count_retention() {
    let mut plan = DelayPlan {
        seed: 52,
        size: 1.0,
        center_ms: 40.0,
        spread: 0.8,
        regularity: 0.2,
        distribution: Distribution::Logarithmic,
        manual_ms: [None; MAX_LINES],
        locked: [false; MAX_LINES],
    };
    let initial = plan.regenerate(48_000.0, DelayLines::Sixteen).unwrap();
    assert_eq!(
        initial,
        plan.regenerate(48_000.0, DelayLines::Sixteen).unwrap()
    );
    plan.locked[0] = true;
    plan.seed += 1;
    let changed = plan.regenerate(48_000.0, DelayLines::Four).unwrap();
    assert_eq!(initial.samples()[0], changed.samples()[0]);
    assert_ne!(initial.samples()[1..4], changed.samples()[1..4]);
    let restored = plan.lengths(48_000.0, DelayLines::Sixteen).unwrap();
    assert_eq!(initial.samples()[4..], restored.samples()[4..]);
    assert_eq!(plan.lengths(48_000.0, DelayLines::Four).unwrap(), changed);
}

#[test]
fn invalid_structures_rejected_before_activation() {
    let mut c = config();
    c.diffusion = DiffusionConfig::AllPass {
        coefficient: 1.0,
        delay_samples: [16; MAX_LINES],
    };
    assert!(Network::prepare(spec(), &c).is_err());
    c.diffusion = DiffusionConfig::Scattering {
        seed: 0,
        stage_delays: vec![],
    };
    assert!(Network::prepare(spec(), &c).is_err());
    c.diffusion = DiffusionConfig::Matrix;
    c.lengths = DelayLengths::new(96_000.0, DelayLines::Four, &[11.0; 4]).unwrap();
    assert!(Network::prepare(spec(), &c).is_err());
}

#[test]
fn parametric_decay_points_and_bypass() {
    let mut curve = DecayCurve {
        seconds: 3.0,
        points: vec![DecayPoint {
            shape: Shape::Bell,
            frequency: 1000.0,
            ratio: 2.0,
            q: 1.0,
            bypass: false,
        }],
    };
    assert!((curve.target_seconds(48_000.0, 1000.0).unwrap() - 6.0).abs() < 0.01);
    let mut c = config();
    c.decay = curve.clone();
    let mut engine = Network::prepare(spec(), &c).unwrap();
    assert!((0.0..=1.0).contains(&engine.compensation()));
    for i in 0..48_000 {
        assert!(
            engine
                .process([if i == 0 { 1.0 } else { 0.0 }, 0.0])
                .iter()
                .all(|x| x.is_finite())
        );
    }
    curve.points[0].bypass = true;
    assert_eq!(curve.target_seconds(48_000.0, 1000.0), Some(3.0));
}

#[test]
fn reflection_send_changes_only_late_network_input() {
    let mut c = WetConfig {
        network: config(),
        secondary: None,
        reflections: ReflectionConfig::MultiTap {
            taps: vec![Tap {
                samples: 10,
                gain: [[0.5, 0.0], [0.0, 0.5]],
            }],
            late_send: 0.0,
        },
        pre_delay_ms: 0.0,
        temporal: TemporalConfig::default(),
        input_diffusion: InputDiffusionConfig::default(),
        early_gain: 1.0,
        late_gain: 1.0,
        input_gain_db: 0.0,
        input_eq: Vec::new(),
        output_eq: Vec::new(),
    };
    let mut a = WetPath::prepare(spec(), &c).unwrap();
    if let ReflectionConfig::MultiTap { late_send, .. } = &mut c.reflections {
        *late_send = 1.0;
    }
    let mut b = WetPath::prepare(spec(), &c).unwrap();
    let mut different = false;
    for i in 0..3000 {
        let x = [if i == 0 { 1.0 } else { 0.0 }, 0.0];
        let y = a.process(x);
        let z = b.process(x);
        if i == 10 {
            assert_eq!(y, [0.5, 0.0]);
            assert_eq!(y, z);
        }
        if i < 528 {
            assert_eq!(y, z);
        } else {
            different |= y != z;
        }
    }
    assert!(different);
}

#[test]
fn generators_and_modulation_are_bounded() {
    let taps = multi_taps(7, 32, 10, 3000, 0.6, 1.0).unwrap();
    assert_eq!(taps.len(), 32);
    assert!(taps.iter().all(|t| (10..=3000).contains(&t.samples)));
    let room = [5.0, 6.0, 3.0];
    let pos = [[1.0, 1.0, 1.0], [1.2, 1.0, 1.0]];
    assert_eq!(
        first_order_images(48_000.0, room, pos, pos, [0.8; 6], 343.0)
            .unwrap()
            .len(),
        24
    );
    for kind in [
        Waveform::Sine,
        Waveform::Triangle,
        Waveform::SampleHold,
        Waveform::SmoothRandom,
        Waveform::RandomWalk,
        Waveform::Envelope,
    ] {
        let mut a = Source::new(kind, 2.0, 1000.0, 8, 0.01, 0.1).unwrap();
        let mut b = Source::new(kind, 2.0, 1000.0, 8, 0.01, 0.1).unwrap();
        assert!(a.set_tempo(120.0, 2.0));
        assert!(b.set_tempo(120.0, 2.0));
        for _ in 0..2000 {
            let value = a.tick(0.4);
            assert!((-1.000001..=1.000001).contains(&value));
            assert_eq!(value, b.tick(0.4));
        }
    }
}
