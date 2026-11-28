use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::modulation::Waveform;
use reverb_effects::Effect;
use reverb_engine::Reverb;
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_engine::live::UpdateKind;
use reverb_engine::modulation::{FxPath, ModulationConfig, Route, SourceConfig, Target};
use reverb_presets::{Preset, Scope, Settings};

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}
fn settings() -> Settings {
    let mut s = Settings::default();
    s.chains.definitions.push(ChainDefinition {
        mix: 1.0,
        bypass: false,
        modules: vec![EffectSlot {
            effect: Effect::Saturation { drive: 2.0 },
            mix: 0.0,
            bypass: false,
        }],
    });
    s.chains.parallel = Some(0);
    s.modulation = ModulationConfig {
        sources: vec![SourceConfig {
            waveform: Waveform::Envelope,
            attack_seconds: 0.005,
            ..SourceConfig::default()
        }],
        routes: vec![Route {
            source: 0,
            target: Target::ModuleMix {
                path: FxPath::Parallel,
                slot: 0,
            },
            depth: 1.0,
            bypass: false,
        }],
    };
    s
}
fn engine(s: &Settings) -> Reverb {
    Reverb::from_prepared(spec(), s.prepare(spec()).unwrap(), 100.0).unwrap()
}

#[test]
fn old_settings_and_modulation_preset_roundtrip() {
    let original = Settings::default();
    let json = serde_json::to_value(&original).unwrap();
    assert!(json.get("modulation").is_none());
    assert_eq!(serde_json::from_value::<Settings>(json).unwrap(), original);
    let s = settings();
    assert_eq!(
        serde_json::from_str::<Settings>(&serde_json::to_string(&s).unwrap()).unwrap(),
        s
    );
    let preset = Preset::capture(&s, Scope::Modulation, 0, 0).unwrap();
    let restored = Preset::from_json(&preset.to_json().unwrap()).unwrap();
    assert_eq!(restored.scope(), Scope::Modulation);
    let next = restored.apply(&original, 0, 0, spec()).unwrap();
    assert_eq!(next.modulation, s.modulation);
    assert_eq!(next.chains, original.chains);
    assert_eq!(next.decay, original.decay);
    assert!(matches!(
        s.prepare_update(&original, spec()).unwrap().kind,
        UpdateKind::Graph(_)
    ));
    let mut invalid = s.clone();
    invalid.modulation.routes[0].source = 99;
    assert!(invalid.prepare(spec()).is_err());
}

#[test]
fn zero_base_mix_can_be_activated_and_master_zero_keeps_baseline() {
    let s = settings();
    let mut base = s.clone();
    base.modulation = ModulationConfig::default();
    let mut a = engine(&base);
    let mut b = engine(&s);
    let mut c = engine(&s);
    c.set_modulation_depth(0.0);
    c.reset();
    let mut differs = false;
    for _ in 0..10_000 {
        let original = a.process_frame(0.4, -0.2);
        let modulated = b.process_frame(0.4, -0.2);
        let muted = c.process_frame(0.4, -0.2);
        assert!(modulated.iter().all(|v| v.is_finite()));
        differs |= (original[0] - modulated[0]).abs() > 0.01;
        assert!((original[0] - muted[0]).abs() < 1e-6);
        assert!((original[1] - muted[1]).abs() < 1e-6);
    }
    assert!(differs);
    assert!(!b.faulted());
}

#[test]
fn native_stereo_parameter_routes_change_audio() {
    use reverb_effects::{StereoParameter, Texture};
    let mut s = settings();
    s.chains.definitions[0].modules[0] = EffectSlot {
        effect: Effect::Texture(Texture::Spatial {
            rate_hz: 0.8,
            depth: 0.0,
        }),
        mix: 1.0,
        bypass: false,
    };
    s.modulation.routes[0].target = Target::ModuleParameter {
        path: FxPath::Parallel,
        slot: 0,
        parameter: StereoParameter::DriftDepth,
    };
    let mut base = s.clone();
    base.modulation = ModulationConfig::default();
    let mut a = engine(&base);
    let mut b = engine(&s);
    let mut differs = false;
    for _ in 0..24_000 {
        let original = a.process_frame(0.4, 0.0);
        let modulated = b.process_frame(0.4, 0.0);
        assert!(modulated.iter().all(|v| v.is_finite()));
        differs |= (modulated[1] - original[1]).abs() > 0.01;
    }
    assert!(differs);
}

#[test]
fn observed_modulation_values_do_not_change_processing() {
    let settings = settings();
    let mut observed = engine(&settings);
    let mut baseline = engine(&settings);
    let mut has_value = false;
    for _ in 0..4096 {
        assert_eq!(
            observed.process_frame(0.4, -0.2),
            baseline.process_frame(0.4, -0.2)
        );
        let values = observed.modulation_source_values();
        has_value |= values[0].is_some_and(|v| v > 0.0);
        assert!(values[1..].iter().all(Option::is_none));
        assert_eq!(observed.transition_stage(), 0);
    }
    assert!(has_value);
}
