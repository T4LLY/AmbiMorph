use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_effects::Effect;
use reverb_engine::Reverb;
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_engine::handoff::ownership_channel;
use reverb_engine::live::{LiveEdit, UpdateKind};
use reverb_presets::{AUDITION_NAMES, History, Preset, Scope, Settings, audition};

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}

#[test]
fn chain_update_reuses_live_network_and_retires_on_control_side() {
    let spec = spec();
    let initial = Settings::default();
    let mut reverb =
        Reverb::from_prepared(spec, initial.prepare(spec).unwrap(), initial.mix).unwrap();
    for i in 0..3000 {
        reverb.process_frame(if i == 0 { 1.0 } else { 0.0 }, 0.0);
    }
    let energy = reverb.network().stored_main_energy();
    assert!(energy > 0.0);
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
    let update = next.prepare_update(&initial, spec).unwrap();
    assert!(matches!(&update.kind, UpdateKind::Chains(_)));
    let (mut control, mut audio) = ownership_channel();
    let mut live = LiveEdit::default();
    control.submit_latest(update);
    assert!(live.service(&mut reverb, &mut audio, 48, true));
    assert_eq!(energy, reverb.network().stored_main_energy());
    for _ in 0..48 {
        reverb.process_frame(0.0, 0.0);
    }
    live.service(&mut reverb, &mut audio, 48, true);
    assert!(control.reclaim().unwrap().applied);
    assert_eq!(reverb.network().active_modules(), 1);
}

#[test]
fn audition_candidates_prepare_and_full_graph_roundtrips() {
    for (index, _) in AUDITION_NAMES.iter().enumerate() {
        let settings = audition(index).unwrap();
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
            let preset = Preset::capture(&settings, Scope::Full, 0, 0).unwrap();
            let restored = Preset::from_json(&preset.to_json().unwrap())
                .unwrap()
                .apply(&Settings::default(), 0, 0, spec)
                .unwrap();
            assert_eq!(restored, settings);
        }
    }
}

#[test]
fn history_undo_redo_and_ab_preserve_values() {
    let a = Settings::default();
    let mut b = a.clone();
    b.mix = 75.0;
    let mut history = History::default();
    history.record(a.clone());
    assert_eq!(history.undo(&b, spec()).unwrap(), Some(a.clone()));
    assert_eq!(history.redo(&a, spec()).unwrap(), Some(b.clone()));
    assert_eq!(history.swap_ab(&a, spec()).unwrap(), None);
    assert_eq!(history.swap_ab(&b, spec()).unwrap(), Some(a));
}

#[test]
fn texture_candidates_route_effects_outside_feedback() {
    for index in 15..AUDITION_NAMES.len() {
        let settings = audition(index).unwrap();
        assert!(settings.chains.pre.is_some());
        assert!(settings.chains.post.is_some());
        assert!(settings.chains.lines.iter().all(Option::is_none));
        for assignment in [
            settings.chains.pre,
            settings.chains.post,
            settings.chains.parallel,
        ]
        .into_iter()
        .flatten()
        {
            let chain = &settings.chains.definitions[assignment];
            assert!(!chain.bypass && chain.mix > 0.0);
            assert!(
                chain
                    .modules
                    .iter()
                    .all(|slot| !slot.bypass && slot.mix > 0.0 && slot.effect.external_only())
            );
        }
    }
    assert!(audition(AUDITION_NAMES.len()).is_none());
}

#[test]
fn live_line_count_and_assigned_fx_updates_reach_audio() {
    use reverb_parameters::DelayLines;
    let spec = spec();
    let mut current = Settings::default();
    current.mix = 100.0;
    let mut reverb =
        Reverb::from_prepared(spec, current.prepare(spec).unwrap(), current.mix).unwrap();
    let (mut control, mut audio) = ownership_channel();
    let mut live = LiveEdit::default();
    let mut candidates = Vec::new();
    for count in [DelayLines::Sixteen, DelayLines::Four, DelayLines::Eight] {
        let mut next = current.clone();
        next.network.lines = count;
        candidates.push(next.clone());
        current = next;
    }
    current.chains.definitions.push(ChainDefinition {
        modules: vec![EffectSlot {
            effect: Effect::Saturation { drive: 1.5 },
            mix: 1.0,
            bypass: false,
        }],
        mix: 1.0,
        bypass: false,
    });
    current.chains.post = Some(0);
    candidates.push(current.clone());
    current.chains.definitions[0].modules[0].effect = Effect::Saturation { drive: 5.0 };
    candidates.push(current);
    let mut previous = Settings::default();
    previous.mix = 100.0;
    for next in candidates {
        control.submit_latest(next.prepare_update(&previous, spec).unwrap());
        assert!(live.service(&mut reverb, &mut audio, 48, true));
        for _ in 0..48 {
            reverb.process_frame(0.1, -0.1);
        }
        live.service(&mut reverb, &mut audio, 48, true);
        assert!(control.reclaim().unwrap().applied);
        assert_eq!(reverb.network().line_count(), next.network.lines.count());
        reverb.reset();
        let mut expected =
            Reverb::from_prepared(spec, next.prepare(spec).unwrap(), next.mix).unwrap();
        for i in 0..4096 {
            let x = if i == 0 { 0.8 } else { 0.0 };
            let actual = reverb.process_frame(x, 0.0);
            let reference = expected.process_frame(x, 0.0);
            assert_eq!(
                actual, reference,
                "acknowledged graph differs from newly prepared graph"
            );
        }
        previous = next;
    }
}
