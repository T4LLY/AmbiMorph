use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_effects::{Effect, Texture};
use reverb_engine::Reverb;
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_engine::live::UpdateKind;
use reverb_presets::Settings;

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}
fn chain(effect: Effect) -> ChainDefinition {
    ChainDefinition {
        modules: vec![EffectSlot {
            effect,
            mix: 1.0,
            bypass: false,
        }],
        mix: 0.5,
        bypass: false,
    }
}

#[test]
fn old_settings_default_to_no_external_fx() {
    let original = Settings::default();
    let mut json = serde_json::to_value(&original).unwrap();
    let chains = json["chains"].as_object_mut().unwrap();
    for key in ["pre", "post", "parallel"] {
        chains.remove(key);
    }
    let restored: Settings = serde_json::from_value(json).unwrap();
    assert_eq!(original, restored);
}

#[test]
fn routing_and_updates_are_validated_transactionally() {
    let original = Settings::default();
    let mut next = original.clone();
    next.chains
        .definitions
        .push(chain(Effect::Texture(Texture::Spectral {
            block: 1024,
            radius: 3,
            persistence: 0.7,
        })));
    next.chains.pre = Some(0);
    assert!(next.prepare(spec()).is_ok());
    assert!(matches!(
        next.prepare_update(&original, spec()).unwrap().kind,
        UpdateKind::Graph(_)
    ));
    let mut changed = next.clone();
    changed.chains.definitions[0].mix = 0.25;
    assert!(matches!(
        changed.prepare_update(&next, spec()).unwrap().kind,
        UpdateKind::Graph(_)
    ));
    changed.chains.lines[0] = Some(0);
    assert!(changed.prepare(spec()).is_err());
    changed.chains.lines[0] = None;
    changed.chains.post = Some(99);
    assert!(changed.prepare(spec()).is_err());
}

#[test]
fn parallel_adds_texture_and_bypass_restores_original_wet() {
    let original = Settings::default();
    let mut settings = original.clone();
    settings
        .chains
        .definitions
        .push(chain(Effect::Saturation { drive: 1.0 }));
    settings.chains.parallel = Some(0);
    let mut a = Reverb::from_prepared(spec(), original.prepare(spec()).unwrap(), 100.0).unwrap();
    let mut b = Reverb::from_prepared(spec(), settings.prepare(spec()).unwrap(), 100.0).unwrap();
    assert!(b.fx_memory_bytes() > a.fx_memory_bytes());
    settings.chains.definitions[0].bypass = true;
    let mut c = Reverb::from_prepared(spec(), settings.prepare(spec()).unwrap(), 100.0).unwrap();
    let input = [0.4, -0.2];
    let dry_wet = a.process_frame(input[0], input[1]);
    let with_parallel = b.process_frame(input[0], input[1]);
    assert_ne!(dry_wet, with_parallel);
    assert_eq!(dry_wet, c.process_frame(input[0], input[1]));
    for _ in 0..5000 {
        assert_eq!(a.process_frame(0.0, 0.0), c.process_frame(0.0, 0.0));
    }
}

#[test]
fn stereo_texture_roundtrips_and_runs_on_parallel_only_when_assigned() {
    let mut settings = Settings::default();
    settings
        .chains
        .definitions
        .push(chain(Effect::Texture(Texture::Spatial {
            rate_hz: 0.7,
            depth: 0.9,
        })));
    settings.chains.parallel = Some(0);
    let json = serde_json::to_string(&settings).unwrap();
    let restored: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, settings);
    let mut wet = Reverb::from_prepared(spec(), restored.prepare(spec()).unwrap(), 100.0).unwrap();
    let mut baseline = restored.clone();
    baseline.chains.parallel = None;
    let mut dry = Reverb::from_prepared(spec(), baseline.prepare(spec()).unwrap(), 100.0).unwrap();
    let mut differs = false;
    for _ in 0..24000 {
        let a = wet.process_frame(0.1, 0.0);
        let b = dry.process_frame(0.1, 0.0);
        differs |= (a[1] - b[1]).abs() > 1e-4;
    }
    assert!(differs);
    baseline.chains.lines[0] = Some(0);
    assert!(baseline.prepare(spec()).is_err());
}
