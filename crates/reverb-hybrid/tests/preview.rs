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
