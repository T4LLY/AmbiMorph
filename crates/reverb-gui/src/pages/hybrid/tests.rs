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
