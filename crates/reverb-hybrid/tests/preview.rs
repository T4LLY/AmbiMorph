use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::freeze::{FreezeError, FreezeMode, FreezeSettings};
use reverb_engine::Reverb;
use reverb_hybrid::IrRoute;
use reverb_hybrid::preview::{OuterRoute, PrepareLimits, PreviewConfig, PreviewSlot};
use reverb_ir::{IrAsset, Mapping, ResampleGain};
use reverb_presets::Settings;
use std::sync::Arc;

fn spec(layout: BusLayout) -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, layout).unwrap()
}

fn config(route: OuterRoute, ir_route: IrRoute) -> PreviewConfig {
    let slot = |gain| PreviewSlot {
        asset: Arc::new(IrAsset::from_channels(48_000, vec![vec![1.0], vec![1.0]], 1).unwrap()),
        mapping: Mapping::Stereo { left: 0, right: 1 },
        source: None,
        gain,
    };
    PreviewConfig {
        route,
        ir_route,
        slots: [Some(slot(2.0)), Some(slot(3.0))],
        partitions: vec![8, 32],
        resample_radius: 8,
        resample_gain: ResampleGain::Waveform,
        limits: PrepareLimits {
            max_ir_frames: 4096,
            max_buffer_bytes: 1024 * 1024,
        },
        max_work: 100_000,
        fdn_gain: 1.0,
        ir_gain: 1.0,
        retirement_fade_ms: None,
        embed_in_state: false,
        max_embedded_bytes: None,
        freeze_fdn: false,
        max_live_buffer_bytes: None,
        retirement_hold_ms: None,
    }
}

fn engine(spec: PrepareSpec, settings: &Settings, config: &PreviewConfig, mix: f32) -> Reverb {
    let mut wet = settings.prepare(spec).unwrap();
    config.install(spec, &mut wet).unwrap();
    Reverb::from_prepared(spec, wet, mix).unwrap()
}

#[test]
fn ir_routes_share_single_dry_path_and_support_mono_bus() {
    for layout in [BusLayout::StereoToStereo, BusLayout::MonoToStereo] {
        for (route, gain) in [
            (IrRoute::AOnly, 2.0),
            (IrRoute::BOnly, 3.0),
            (IrRoute::Parallel, 5.0),
            (IrRoute::AThenB, 6.0),
            (IrRoute::BThenA, 6.0),
        ] {
            let spec = spec(layout);
            let mut dsp = engine(
                spec,
                &Settings::default(),
                &config(OuterRoute::IrOnly, route),
                50.0,
            );
            let input = [0.25, -0.125];
            let dry = if layout == BusLayout::MonoToStereo {
                [input[0]; 2]
            } else {
                input
            };
            let result = dsp.process_frame(input[0], input[1]);
            for (actual, dry) in result.into_iter().zip(dry) {
                assert!(
                    (actual - dry * (0.5 + 0.5 * gain)).abs() < 1e-6,
                    "{layout:?} {route:?} {result:?}"
                );
            }
            dsp.reset();
            assert_eq!(dsp.process_frame(0.0, 0.0), [0.0; 2]);
        }
    }
}

#[test]
fn outer_serial_and_parallel_routes_agree_with_unity_ir_reference() {
    let spec = spec(BusLayout::StereoToStereo);
    let settings = Settings::default();
    for route in [
        OuterRoute::Parallel,
        OuterRoute::IrThenFdn,
        OuterRoute::FdnThenIr,
    ] {
        let mut c = config(route, IrRoute::AOnly);
        c.slots[0].as_mut().unwrap().gain = 1.0;
        let mut dsp = engine(spec, &settings, &c, 100.0);
        let mut fdn = Reverb::from_prepared(spec, settings.prepare(spec).unwrap(), 100.0).unwrap();
        for n in 0..8192 {
            let input = if n == 0 { [0.25, -0.125] } else { [0.0; 2] };
            let mut expected = fdn.process_frame(input[0], input[1]);
            if route == OuterRoute::Parallel {
                expected = std::array::from_fn(|i| expected[i] + input[i]);
            }
            let result = dsp.process_frame(input[0], input[1]);
            for (actual, expected) in result.into_iter().zip(expected) {
                assert!((actual - expected).abs() < 1e-6, "{route:?} {n} {result:?}");
            }
        }
    }
}

#[test]
fn hybrid_uses_common_input_gain_and_predelay_and_rejects_freeze() {
    let spec = spec(BusLayout::StereoToStereo);
    let mut settings = Settings::default();
    settings.pre_delay_ms = 1.0;
    settings.input_gain_db = -6.0;
    let mut dsp = engine(
        spec,
        &settings,
        &config(OuterRoute::IrOnly, IrRoute::AOnly),
        100.0,
    );
    for n in 0..=48 {
        let input = if n == 0 { 0.25 } else { 0.0 };
        let out = dsp.process_frame(input, input);
        let target = if n == 48 {
            0.5 * 10.0_f32.powf(-6.0 / 20.0)
        } else {
            0.0
        };
        assert!((out[0] - target).abs() < 1e-6, "{n} {out:?}");
    }
    assert_eq!(
        dsp.set_freeze(FreezeSettings {
            mode: FreezeMode::Static,
            input_blend: 0.0,
            leakage: 0.0,
            evolution: 0.0,
            max_restore_gain: 1.0,
            transition_samples: 32,
        }),
        Err(FreezeError::UnsupportedNetwork)
    );
}

#[test]
fn invalid_assets_and_limits_do_not_install_partial_routes() {
    let spec = spec(BusLayout::StereoToStereo);
    let settings = Settings::default();
    let mut wet = settings.prepare(spec).unwrap();
    let mut c = config(OuterRoute::IrOnly, IrRoute::Parallel);
    c.slots[1] = None;
    assert!(c.install(spec, &mut wet).is_err());
    c = config(OuterRoute::IrOnly, IrRoute::Parallel);
    c.limits.max_buffer_bytes = 1;
    assert!(c.install(spec, &mut wet).is_err());
    c = config(OuterRoute::IrOnly, IrRoute::Parallel);
    c.max_work = 1;
    assert!(c.install(spec, &mut wet).is_err());
    let mut dsp = Reverb::from_prepared(spec, wet, 100.0).unwrap();
    let mut reference =
        Reverb::from_prepared(spec, settings.prepare(spec).unwrap(), 100.0).unwrap();
    for _ in 0..4096 {
        assert_eq!(
            dsp.process_frame(0.25, 0.0),
            reference.process_frame(0.25, 0.0)
        );
    }
}

#[test]
fn replacement_clocks_old_ir_tail_without_reinjecting_new_input() {
    let spec = spec(BusLayout::StereoToStereo);
    let settings = Settings::default();
    let mut old = config(OuterRoute::IrOnly, IrRoute::AOnly);
    old.slots[0].as_mut().unwrap().asset =
        Arc::new(IrAsset::from_channels(48_000, vec![vec![1.0, 0.5]; 2], 2).unwrap());
    let mut dsp = engine(spec, &settings, &old, 100.0);
    assert_eq!(dsp.process_frame(0.25, 0.25), [0.5; 2]);
    let mut next = settings.prepare(spec).unwrap();
    config(OuterRoute::IrOnly, IrRoute::AOnly)
        .install(spec, &mut next)
        .unwrap();
    let mut next = Some(next);
    assert!(dsp.replace_wet(&mut next, 4));
    // Old tail only at t=0, not old direct response to the new input.
    assert_eq!(dsp.process_frame(0.5, 0.5), [0.25; 2]);
    for _ in 0..3 {
        dsp.process_frame(0.0, 0.0);
    }
    assert!(dsp.reclaim_wet().is_some());
    assert_eq!(dsp.process_frame(0.25, 0.25), [0.5; 2]);
}

#[test]
fn er_tail_windows_ir_without_shifting_and_skips_algorithmic_reflections() {
    use reverb_hybrid::preview::ErTailConfig;
    use reverb_presets::Reflections;
    let spec = spec(BusLayout::StereoToStereo);
    let mut settings = Settings::default();
    settings.reflections = Reflections::MultiTap;
    settings.late_send = 0.5;
    let mut reference_settings = settings.clone();
    reference_settings.reflections = Reflections::Off;
    let mut c = config(
        OuterRoute::ErTail(ErTailConfig {
            start_ms: 1,
            end_ms: 4,
            fade_ms: 1,
            tail_delay_ms: 5,
        }),
        IrRoute::AOnly,
    );
    let mut taps = vec![0.0; 256];
    taps[0] = 1.0;
    taps[48] = 0.5;
    taps[168] = 1.0;
    taps[191] = 1.0;
    taps[200] = 1.0;
    let original = Arc::new(IrAsset::from_channels(48_000, vec![taps; 2], 256).unwrap());
    let slot = c.slots[0].as_mut().unwrap();
    slot.asset = original.clone();
    slot.gain = 1.0;
    let mut dsp = engine(spec, &settings, &c, 100.0);
    let mut reference =
        Reverb::from_prepared(spec, reference_settings.prepare(spec).unwrap(), 100.0).unwrap();
    for n in 0..8192 {
        let input = if n == 0 { 0.25 } else { 0.0 };
        let mut expected = reference.process_frame(
            if n == 240 { 0.25 } else { 0.0 },
            if n == 240 { 0.25 } else { 0.0 },
        );
        let ir = match n {
            48 => 0.125,
            168 => 0.25 * 23.0 / 48.0,
            _ => 0.0,
        };
        expected = expected.map(|v| v + ir);
        let actual = dsp.process_frame(input, input);
        for (a, b) in actual.into_iter().zip(expected) {
            assert!((a - b).abs() < 1e-5, "{n} {actual:?} {expected:?}");
        }
    }
    assert_eq!(original.channels()[0][0], 1.0);
    assert_eq!(original.frames(), 256);
    dsp.reset();
    for _ in 0..512 {
        assert_eq!(dsp.process_frame(0.0, 0.0), [0.0; 2]);
    }
}

#[test]
fn invalid_er_tail_configuration_and_retirement_budget_are_rejected() {
    use reverb_hybrid::preview::ErTailConfig;
    let spec = spec(BusLayout::StereoToStereo);
    let mut wet = Settings::default().prepare(spec).unwrap();
    let er = ErTailConfig {
        start_ms: 0,
        end_ms: 1,
        fade_ms: 1,
        tail_delay_ms: 0,
    };
    let mut c = config(OuterRoute::ErTail(er), IrRoute::AOnly);
    assert!(c.install(spec, &mut wet).is_err()); // 1-sample IR cannot cover 1 ms
    c.slots[0].as_mut().unwrap().asset =
        Arc::new(IrAsset::from_channels(48_000, vec![vec![0.1; 64]; 2], 64).unwrap());
    c.ir_route = IrRoute::AThenB;
    assert!(c.install(spec, &mut wet).is_err());
    c.ir_route = IrRoute::AOnly;
    c.route = OuterRoute::ErTail(ErTailConfig {
        tail_delay_ms: 100,
        ..er
    });
    assert!(c.install(spec, &mut wet).is_err()); // exceeds 4096 frames
    c.route = OuterRoute::ErTail(ErTailConfig {
        tail_delay_ms: 1,
        ..er
    });
    c.limits.max_buffer_bytes = 8;
    assert!(c.install(spec, &mut wet).is_err());
    c.limits.max_buffer_bytes = 1024 * 1024;
    c.retirement_fade_ms = Some(100);
    assert!(c.install(spec, &mut wet).is_err());
    c.retirement_fade_ms = None;
    assert!(c.install(spec, &mut wet).is_ok());
}

#[test]
fn explicit_retirement_fade_extends_graph_handoff() {
    let spec = spec(BusLayout::StereoToStereo);
    let settings = Settings::default();
    let mut c = config(OuterRoute::IrOnly, IrRoute::AOnly);
    c.retirement_fade_ms = Some(2); // 96 samples
    let mut dsp = engine(spec, &settings, &c, 100.0);
    let mut next = Some(settings.prepare(spec).unwrap());
    assert!(dsp.replace_wet(&mut next, 4));
    for _ in 0..95 {
        dsp.process_frame(0.0, 0.0);
        assert!(dsp.reclaim_wet().is_none());
    }
    dsp.process_frame(0.0, 0.0);
    assert!(dsp.reclaim_wet().is_some());
}

#[test]
fn embedded_asset_state_roundtrips_with_history_and_partial_presets() {
    use reverb_hybrid::asset_state::EditSource;
    use reverb_ir::offline::{ALGORITHM_VERSION, EditRecipe};
    use reverb_presets::{History, Preset, Scope};
    let spec = spec(BusLayout::StereoToStereo);
    let initial = Settings::default();
    let mut c = config(OuterRoute::IrOnly, IrRoute::AOnly);
    let slot = c.slots[0].as_mut().unwrap();
    slot.source = Some(EditSource {
        original: slot.asset.clone(),
        recipe: EditRecipe {
            version: ALGORITHM_VERSION,
            original_id: slot.asset.content_id(),
            edits: vec![],
        },
    });
    let mut session = initial.clone();
    session.hybrid = Some(Arc::new(c.clone()));
    let restored: Settings =
        serde_json::from_str(&serde_json::to_string(&session).unwrap()).unwrap();
    assert_eq!(restored, initial);
    c.embed_in_state = true;
    c.max_embedded_bytes = Some(1024);
    let mut saved = initial.clone();
    saved.hybrid = Some(Arc::new(c));
    let json = serde_json::to_string(&saved).unwrap();
    let restored: Settings = serde_json::from_str(&json).unwrap();
    assert_eq!(restored, saved);
    let mut dsp = Reverb::from_prepared(spec, restored.prepare(spec).unwrap(), 100.0).unwrap();
    assert_eq!(dsp.process_frame(0.25, -0.25), [0.5, -0.5]);
    let mut base = initial.clone();
    base.mix = 72.0;
    let p = Preset::capture(&saved, Scope::Hybrid, 0, 0).unwrap();
    let next = Preset::from_json(&p.to_json().unwrap())
        .unwrap()
        .apply(&base, 0, 0, spec)
        .unwrap();
    assert_eq!(next.hybrid, saved.hybrid);
    assert_eq!(next.mix, 72.0);
    let full = Preset::capture(&saved, Scope::Full, 0, 0).unwrap();
    assert_eq!(
        Preset::from_json(&full.to_json().unwrap())
            .unwrap()
            .apply(&base, 0, 0, spec)
            .unwrap(),
        saved
    );
    let mut history = History::default();
    history.record(initial.clone());
    assert_eq!(history.undo(&saved, spec).unwrap(), Some(initial.clone()));
    assert_eq!(history.redo(&initial, spec).unwrap(), Some(saved));
    let mut tampered: serde_json::Value = serde_json::from_str(&json).unwrap();
    tampered["hybrid"]["slots"][0]["asset"]["content_id"] = serde_json::json!(0);
    assert!(serde_json::from_value::<Settings>(tampered).is_err());
}

#[test]
fn mixed_freeze_stops_new_external_excitation_and_drains_fir() {
    let spec = spec(BusLayout::StereoToStereo);
    let mut c = config(OuterRoute::Parallel, IrRoute::AOnly);
    c.freeze_fdn = true;
    c.fdn_gain = 0.0;
    let mut dsp = engine(spec, &Settings::default(), &c, 100.0);
    let mut freeze = FreezeSettings {
        mode: FreezeMode::Static,
        input_blend: 0.0,
        leakage: 0.0,
        evolution: 0.0,
        max_restore_gain: 1.0,
        transition_samples: 16,
    };
    dsp.set_freeze(freeze).unwrap();
    for _ in 0..16 {
        dsp.process_frame(0.0, 0.0);
    }
    assert!(dsp.freeze_active());
    assert_eq!(dsp.process_frame(1.0, 1.0), [0.0; 2]);
    freeze.mode = FreezeMode::Off;
    dsp.set_freeze(freeze).unwrap();
    for _ in 0..16 {
        dsp.process_frame(0.0, 0.0);
    }
    assert!(!dsp.freeze_active());
    assert_eq!(dsp.process_frame(0.25, 0.25), [0.5; 2]);
}

#[test]
fn explicit_hold_preserves_old_delayed_tap_and_live_budget_rejects_replacement() {
    let spec = spec(BusLayout::StereoToStereo);
    let settings = Settings::default();
    let mut c = config(OuterRoute::IrOnly, IrRoute::AOnly);
    let mut impulse = vec![0.0; 64];
    impulse[48] = 1.0;
    c.slots[0].as_mut().unwrap().asset =
        Arc::new(IrAsset::from_channels(48_000, vec![impulse.clone(), impulse], 64).unwrap());
    c.retirement_hold_ms = Some(2);
    let mut dsp = engine(spec, &settings, &c, 100.0);
    c.max_live_buffer_bytes = Some(dsp.fx_memory_bytes());
    let mut candidate = settings.prepare(spec).unwrap();
    c.install(spec, &mut candidate).unwrap();
    let mut rejected = Some(candidate);
    assert!(!dsp.replace_wet(&mut rejected, 4));
    assert!(rejected.is_some());
    assert_eq!(dsp.process_frame(0.25, 0.25), [0.0; 2]);
    let mut next = Some(settings.prepare(spec).unwrap());
    assert!(dsp.replace_wet(&mut next, 4));
    for n in 1..=100 {
        let output = dsp.process_frame(0.0, 0.0);
        let expected = if n == 48 { 0.5 } else { 0.0 };
        for actual in output {
            assert!((actual - expected).abs() < 1e-6, "{n}: {actual}");
        }
        if n < 100 {
            assert!(dsp.reclaim_wet().is_none());
        }
    }
    assert!(dsp.reclaim_wet().is_some());
}

#[test]
fn measured_alignment_returns_bounded_time_and_level() {
    use reverb_hybrid::alignment::suggest;
    use reverb_hybrid::preview::ErTailConfig;
    use reverb_ir::offline::{Job, JobControl, Limits};
    let spec = spec(BusLayout::StereoToStereo);
    let settings = Settings::default();
    let mut c = config(
        OuterRoute::ErTail(ErTailConfig {
            start_ms: 0,
            end_ms: 80,
            fade_ms: 10,
            tail_delay_ms: 0,
        }),
        IrRoute::AOnly,
    );
    c.slots[0].as_mut().unwrap().asset =
        Arc::new(IrAsset::from_channels(48_000, vec![vec![0.01; 3840]; 2], 3840).unwrap());
    let control = JobControl::default();
    let mut job = Job::new(
        Limits {
            max_frames: 4096,
            max_work: 100_000,
        },
        &control,
    );
    let result = suggest(
        spec,
        &c,
        || settings.prepare_algorithmic(spec),
        -60.0,
        100.0,
        &mut job,
    )
    .unwrap();
    assert!(result.tail_delay_ms <= 70);
    assert!(result.fdn_gain.is_finite() && result.fdn_gain > 0.0 && result.fdn_gain <= 100.0);
    control.cancel();
    assert!(
        suggest(
            spec,
            &c,
            || settings.prepare_algorithmic(spec),
            -60.0,
            100.0,
            &mut job
        )
        .is_err()
    );
}

#[test]
fn ir_partial_preset_preserves_destination_policy_and_validates_limits() {
    use reverb_presets::{Preset, Scope};
    let spec = spec(BusLayout::StereoToStereo);
    let mut source = Settings::default();
    let mut c = config(OuterRoute::IrOnly, IrRoute::AOnly);
    source.hybrid = Some(Arc::new(c.clone()));
    assert!(Preset::capture(&source, Scope::Ir, 0, 0).is_err());
    c.embed_in_state = true;
    c.max_embedded_bytes = Some(1024);
    c.slots[0].as_mut().unwrap().gain = 0.75;
    source.hybrid = Some(Arc::new(c));
    let preset = Preset::capture(&source, Scope::Ir, 0, 0).unwrap();
    let preset = Preset::from_json(&preset.to_json().unwrap()).unwrap();
    assert_eq!(preset.scope(), Scope::Ir);
    assert!(preset.apply(&Settings::default(), 0, 0, spec).is_err());
    let mut destination = Settings::default();
    let mut target = config(OuterRoute::Parallel, IrRoute::BOnly);
    target.fdn_gain = 0.6;
    destination.hybrid = Some(Arc::new(target.clone()));
    destination.mix = 73.0;
    target.slots = source.hybrid.as_ref().unwrap().slots.clone();
    let next = preset.apply(&destination, 0, 0, spec).unwrap();
    assert_eq!(next.hybrid, Some(Arc::new(target)));
    assert_eq!(next.mix, 73.0);
    assert_eq!(next.network, destination.network);
    let invalid = Arc::make_mut(destination.hybrid.as_mut().unwrap());
    invalid.embed_in_state = true;
    invalid.max_embedded_bytes = Some(1);
    assert!(preset.apply(&destination, 0, 0, spec).is_err());
}
