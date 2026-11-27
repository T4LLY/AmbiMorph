use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::freeze::{FreezeMode, FreezeSettings};
use reverb_effects::Effect;
use reverb_engine::Reverb;
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_engine::live::UpdateKind;
use reverb_presets::{DualTankSettings, Preset, Scope, Settings};

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}

fn dual() -> Settings {
    let mut settings = Settings::default();
    settings.network.dual_tank = Some(DualTankSettings::default());
    settings
}

fn engine(settings: &Settings) -> Reverb {
    Reverb::from_prepared(spec(), settings.prepare(spec()).unwrap(), 100.0).unwrap()
}

#[test]
fn legacy_and_network_scope_roundtrip() {
    let single = Settings::default();
    let json = serde_json::to_value(&single).unwrap();
    assert!(json["network"].get("dual_tank").is_none());
    assert_eq!(serde_json::from_value::<Settings>(json).unwrap(), single);
    let settings = dual();
    let preset = Preset::capture(&settings, Scope::Network, 0, 0).unwrap();
    let restored = Preset::from_json(&preset.to_json().unwrap())
        .unwrap()
        .apply(&single, 0, 0, spec())
        .unwrap();
    assert_eq!(restored, settings);
    assert!(
        single
            .prepare(spec())
            .unwrap()
            .secondary_network()
            .is_none()
    );
    assert!(
        restored
            .prepare(spec())
            .unwrap()
            .secondary_network()
            .is_some()
    );
}

#[test]
fn two_tails_are_distinct_and_blend_linearly() {
    let mut a = dual();
    a.network.dual_tank.as_mut().unwrap().balance = 0.0;
    let mut b = a.clone();
    b.network.dual_tank.as_mut().unwrap().balance = 1.0;
    let mut m = b.clone();
    m.network.dual_tank.as_mut().unwrap().balance = 0.5;
    let mut single = a.clone();
    single.network.dual_tank = None;
    let (mut a, mut b, mut m, mut single) = (engine(&a), engine(&b), engine(&m), engine(&single));
    let mut distinct = false;
    for i in 0..12000 {
        let x = if i == 0 { 0.5 } else { 0.0 };
        let aa = a.process_frame(x, 0.0);
        let bb = b.process_frame(x, 0.0);
        let mm = m.process_frame(x, 0.0);
        assert_eq!(aa, single.process_frame(x, 0.0));
        for ch in 0..2 {
            assert!(mm[ch].is_finite());
            assert!((mm[ch] - (aa[ch] + bb[ch]) * 0.5).abs() < 1e-6);
            distinct |= (aa[ch] - bb[ch]).abs() > 1e-5;
        }
    }
    assert!(distinct);
    assert!(a.secondary_network().unwrap().stored_main_energy() > 0.0);
    m.reset();
    assert_eq!(m.process_frame(0.0, 0.0), [0.0; 2]);
}

#[test]
fn dual_updates_validate_and_prepare_both_feedback_chains() {
    let initial = dual();
    let mut next = initial.clone();
    next.chains.definitions.push(ChainDefinition {
        modules: vec![EffectSlot {
            effect: Effect::Saturation { drive: 1.5 },
            mix: 0.5,
            bypass: false,
        }],
        mix: 1.0,
        bypass: false,
    });
    next.chains.lines[0] = Some(0);
    let update = next.prepare_update(&initial, spec()).unwrap();
    let UpdateKind::Graph(Some(wet)) = update.kind else {
        panic!("dual feedback edit must prepare both tanks");
    };
    assert_eq!(wet.network().active_modules(), 1);
    assert_eq!(wet.secondary_network().unwrap().active_modules(), 1);
    let mut invalid = next.clone();
    invalid.network.dual_tank.as_mut().unwrap().balance = f32::NAN;
    assert!(invalid.prepare(spec()).is_err());
    let mut mix_only = next.clone();
    mix_only.mix = 80.0;
    assert!(matches!(
        mix_only.prepare_update(&next, spec()).unwrap().kind,
        UpdateKind::Mix
    ));
}

#[test]
fn freeze_controls_both_main_tanks() {
    let mut reverb = engine(&dual());
    let mut freeze = FreezeSettings {
        mode: FreezeMode::Static,
        input_blend: 0.0,
        leakage: 0.0,
        evolution: 0.0,
        max_restore_gain: 1.0,
        transition_samples: 16,
    };
    reverb.set_freeze(freeze).unwrap();
    for _ in 0..16 {
        reverb.process_frame(0.0, 0.0);
    }
    assert_eq!(reverb.network().freeze_amount(), 1.0);
    assert_eq!(reverb.secondary_network().unwrap().freeze_amount(), 1.0);
    freeze.mode = FreezeMode::Off;
    reverb.set_freeze(freeze).unwrap();
    for _ in 0..16 {
        reverb.process_frame(0.0, 0.0);
    }
    assert!(!reverb.freeze_active());
}
