use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::Reverb;
use reverb_hybrid::IrRoute;
use reverb_hybrid::preview::{ErTailConfig, OuterRoute, PrepareLimits, PreviewConfig, PreviewSlot};
use reverb_ir::{IrAsset, Mapping, ResampleGain};
use reverb_presets::Settings;
use std::sync::Arc;

#[test]
fn live_hybrid_routes_across_rates_and_buses() {
    // A small deterministic fixture at 48 kHz exercises SRC on other rates.
    let mut taps = vec![0.0; 512];
    taps[0] = 0.5;
    taps[120] = 0.25;
    let asset = Arc::new(IrAsset::from_channels(48_000, vec![taps; 2], 512).unwrap());
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        for layout in [BusLayout::MonoToStereo, BusLayout::StereoToStereo] {
            for route in [
                OuterRoute::IrOnly,
                OuterRoute::Parallel,
                OuterRoute::IrThenFdn,
                OuterRoute::FdnThenIr,
                OuterRoute::ErTail(ErTailConfig {
                    start_ms: 0,
                    end_ms: 5,
                    fade_ms: 1,
                    tail_delay_ms: 5,
                }),
            ] {
                for ir_route in [
                    IrRoute::AOnly,
                    IrRoute::BOnly,
                    IrRoute::Parallel,
                    IrRoute::AThenB,
                    IrRoute::BThenA,
                ] {
                    let spec = PrepareSpec::new(rate, 128, layout).unwrap();
                    let slot = || PreviewSlot {
                        asset: asset.clone(),
                        mapping: Mapping::Stereo { left: 0, right: 1 },
                        source: None,
                        gain: 0.5,
                    };
                    let config = PreviewConfig {
                        route,
                        ir_route,
                        slots: [Some(slot()), Some(slot())],
                        partitions: vec![16, 64, 256],
                        resample_radius: 8,
                        resample_gain: ResampleGain::Waveform,
                        limits: PrepareLimits {
                            max_ir_frames: 8192,
                            max_buffer_bytes: 8 * 1024 * 1024,
                        },
                        max_work: 2_000_000,
                        fdn_gain: 0.5,
                        ir_gain: 0.5,
                        retirement_fade_ms: None,
                        embed_in_state: false,
                        max_embedded_bytes: None,
                        freeze_fdn: false,
                        max_live_buffer_bytes: None,
                        retirement_hold_ms: None,
                    };
                    let mut wet = Settings::default().prepare(spec).unwrap();
                    let result = config.install(spec, &mut wet);
                    if matches!(route, OuterRoute::ErTail(_))
                        && matches!(ir_route, IrRoute::AThenB | IrRoute::BThenA)
                    {
                        assert!(result.is_err());
                        continue;
                    }
                    result.unwrap_or_else(|e| {
                        panic!("{rate} {layout:?} {route:?} {ir_route:?}: {e}")
                    });
                    let mut dsp = Reverb::from_prepared(spec, wet, 100.0).unwrap();
                    let mut energy = 0.0_f64;
                    for frame in 0..rate as usize / 5 {
                        let [l, r] = if frame == 0 { [0.25, 0.125] } else { [0.0; 2] };
                        for x in dsp.process_frame(l, r) {
                            assert!(x.is_finite());
                            energy += f64::from(x).powi(2);
                        }
                    }
                    assert!(energy.is_finite() && energy > 0.0);
                    assert!(!dsp.faulted());
                    dsp.reset();
                    for _ in 0..rate as usize / 10 {
                        assert_eq!(dsp.process_frame(0.0, 0.0), [0.0; 2]);
                    }
                }
            }
        }
    }
}
