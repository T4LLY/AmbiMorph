use super::*;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::{Reverb, handoff::ownership_channel, live::LiveEdit};
use reverb_ir::IrAsset;

#[test]
fn applying_hybrid_form_gain_changes_live_audio_and_fdn_route_clears_it() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut model = EditorModel::with_config_dir(None);
    let config = PreviewConfig {
        route: OuterRoute::IrOnly,
        ir_route: IrRoute::AOnly,
        slots: [
            Some(PreviewSlot {
                asset: Arc::new(
                    IrAsset::from_channels(48_000, vec![vec![1.0], vec![1.0]], 1).unwrap(),
                ),
                mapping: Mapping::Stereo { left: 0, right: 1 },
                gain: 1.0,
                source: None,
            }),
            None,
        ],
        partitions: vec![8, 32],
        resample_radius: 8,
        resample_gain: ResampleGain::Waveform,
        limits: PrepareLimits {
            max_ir_frames: 4096,
            max_buffer_bytes: 1024 * 1024,
        },
        max_work: 100_000,
        fdn_gain: 0.0,
        ir_gain: 1.0,
        retirement_fade_ms: None,
        embed_in_state: false,
        max_embedded_bytes: None,
        freeze_fdn: false,
        max_live_buffer_bytes: None,
        retirement_hold_ms: None,
    };
    model.sync.draft.mix = 100.0;
    restore_form(&mut model, &config);
    apply_form(&mut model);
    assert!(model.hybrid.error.is_empty());
    let previous = model.sync.draft.clone();
    let mut engine =
        Reverb::from_prepared(spec, previous.prepare(spec).unwrap(), previous.mix).unwrap();
    assert!((engine.process_frame(0.25, 0.25)[0] - 0.25).abs() < 1e-6);
    model.hybrid.ir_gain = "0.5".into();
    apply_form(&mut model);
    let next = model.sync.draft.clone();
    assert_eq!(next.hybrid.as_ref().unwrap().ir_gain, 0.5);
    let (mut control, mut audio) = ownership_channel();
    let mut live = LiveEdit::default();
    control.submit_latest(next.prepare_update(&previous, spec).unwrap());
    assert!(live.service(&mut engine, &mut audio, 48, true));
    for _ in 0..48 {
        engine.process_frame(0.0, 0.0);
    }
    live.service(&mut engine, &mut audio, 48, true);
    assert!(control.reclaim().unwrap().applied);
    assert!((engine.process_frame(0.25, 0.25)[0] - 0.125).abs() < 1e-6);
    model.route_view = Route::FdnOnly;
    apply_form(&mut model);
    assert!(model.sync.draft.hybrid.is_none());
}

#[test]
fn default_profile_prepares_stereo_and_mono_ir() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    for channels in [1, 2, 4] {
        let mut model = EditorModel::with_config_dir(None);
        let asset =
            Arc::new(IrAsset::from_channels(48_000, vec![vec![0.5; 32]; channels], 32).unwrap());
        let cfg = PreviewConfig {
            route: OuterRoute::IrOnly,
            ir_route: IrRoute::AOnly,
            slots: [
                Some(PreviewSlot {
                    asset,
                    mapping: automatic_mapping(channels).unwrap(),
                    gain: 1.0,
                    source: None,
                }),
                None,
            ],
            partitions: vec![16, 64, 256],
            resample_radius: 16,
            resample_gain: ResampleGain::ImpulseArea,
            limits: PrepareLimits {
                max_ir_frames: 524288,
                max_buffer_bytes: 134217728,
            },
            max_work: 134217728,
            fdn_gain: 0.0,
            ir_gain: 1.0,
            retirement_fade_ms: None,
            embed_in_state: false,
            max_embedded_bytes: Some(1048576),
            freeze_fdn: false,
            max_live_buffer_bytes: Some(268435456),
            retirement_hold_ms: None,
        };
        model.ir.restore_hybrid(&cfg);
        audition_loaded(&mut model, 0);
        stage_form(&mut model, false);
        assert!(model.hybrid.error.is_empty());
        let draft = model.sync.draft.hybrid.as_ref().unwrap();
        assert_eq!(
            draft.slots[0].as_ref().unwrap().mapping,
            automatic_mapping(channels).unwrap()
        );
        assert!(model.sync.draft.prepare(spec).is_ok());
        // A missing B must not replace the valid A graph.
        let previous = model.sync.draft.hybrid.clone();
        model.hybrid.ir_route = Some(IrRoute::BOnly);
        stage_form(&mut model, false);
        assert_eq!(model.sync.draft.hybrid, previous);
        assert!(!model.hybrid.error.is_empty());
        // External restore wins; opening the page must not resubmit A.
        model.sync.draft.hybrid = None;
        observe_draft(&mut model);
        stage_form(&mut model, false);
        assert!(model.sync.draft.hybrid.is_none());
        assert_eq!(model.route_view, Route::FdnOnly);
    }
}

#[test]
fn conv_mix_knob_maps_ends_to_single_routes_and_middle_to_constant_power_parallel() {
    let mut form = Form::default();
    let mut route = Route::FdnOnly;
    assert_eq!(view::conv_mix_percent(&form, route), 0.0);
    for percent in [1.0_f32, 25.0, 50.0, 75.0, 99.0] {
        view::set_conv_mix(&mut form, &mut route, percent);
        assert_eq!(route, Route::Parallel);
        let (fdn, ir): (f32, f32) = (
            form.fdn_gain.parse().unwrap(),
            form.ir_gain.parse().unwrap(),
        );
        assert!((fdn * fdn + ir * ir - 1.0).abs() < 1e-5);
        assert!((view::conv_mix_percent(&form, route) - percent).abs() < 1e-3);
    }
    view::set_conv_mix(&mut form, &mut route, 100.0);
    assert_eq!(route, Route::IrOnly);
    assert_eq!(view::conv_mix_percent(&form, route), 100.0);
    view::set_conv_mix(&mut form, &mut route, 0.0);
    assert_eq!(route, Route::FdnOnly);

    // ER/Tail keeps its route; the knob only balances early IR against late FDN.
    let mut route = Route::ErTail;
    view::set_conv_mix(&mut form, &mut route, 0.0);
    assert_eq!(route, Route::ErTail);
    assert_eq!(form.ir_gain.parse::<f32>().unwrap(), 0.0);
}

#[test]
fn slow_drag_away_from_an_end_accumulates_instead_of_snapping_back() {
    let mut form = Form::default();
    let mut route = Route::FdnOnly;
    for _ in 0..10 {
        let next = view::conv_mix_percent(&form, route) + 0.05;
        view::set_conv_mix(&mut form, &mut route, next);
    }
    assert_eq!(route, Route::Parallel);
    assert!((view::conv_mix_percent(&form, route) - 0.5).abs() < 1e-3);

    form.ir_route = Some(IrRoute::AOnly);
    for _ in 0..10 {
        let next = view::ab_fade_percent(&form) + 0.05;
        view::set_ab_fade(&mut form, next);
    }
    assert_eq!(form.ir_route, Some(IrRoute::Parallel));
    assert!((view::ab_fade_percent(&form) - 0.5).abs() < 1e-3);
}

#[test]
fn ab_fade_knob_selects_a_b_or_constant_power_a_plus_b() {
    let mut form = Form {
        ir_route: Some(IrRoute::Parallel),
        ..Form::default()
    };
    // Unity A and B (the default form) sit in the middle.
    assert!((view::ab_fade_percent(&form) - 50.0).abs() < 1e-3);
    view::set_ab_fade(&mut form, 0.0);
    assert_eq!(form.ir_route, Some(IrRoute::AOnly));
    assert_eq!(view::ab_fade_percent(&form), 0.0);
    view::set_ab_fade(&mut form, 100.0);
    assert_eq!(form.ir_route, Some(IrRoute::BOnly));
    view::set_ab_fade(&mut form, 50.0);
    assert_eq!(form.ir_route, Some(IrRoute::Parallel));
    let [a, b] = form.slot_gain.clone().map(|g| g.parse::<f32>().unwrap());
    assert!((a - b).abs() < 1e-6 && (a * a + b * b - 1.0).abs() < 1e-5);
}
