use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static OPERATIONS: Cell<usize> = const { Cell::new(0) };
}

struct CountingAllocator;

fn record() {
    let _ = TRACKING.try_with(|tracking| {
        if tracking.get() {
            let _ = OPERATIONS.try_with(|operations| operations.set(operations.get() + 1));
        }
    });
}

// Safety: all allocations are delegated unchanged to System; the counters
// are per-thread and never allocate in their initializers.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        record();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        record();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn fft_processing_and_slot_retirement_do_not_allocate_or_free() {
    use reverb_convolution::{Convolver, Matrix, PrepareLimits};
    use reverb_engine::handoff::ownership_channel;
    use reverb_hybrid::{IrSlot, ServiceResult, SlotState};
    let taps = vec![0.001; 4096];
    let limits = PrepareLimits {
        max_ir_frames: 4096,
        max_buffer_bytes: 4 * 1024 * 1024,
    };
    let dsp = Convolver::prepare_nonuniform(Matrix::stereo(&taps, &taps), &[16, 64, 256], limits)
        .unwrap();
    let mut slot = IrSlot::new(limits.max_buffer_bytes);
    let (mut tx, mut rx) = ownership_channel();
    tx.submit_latest(Box::new(SlotState::convolution(dsp, 1.0).unwrap()));
    assert_eq!(slot.service(&mut rx, 0), ServiceResult::Accepted);
    tx.submit_latest(Box::new(SlotState::disabled()));
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    for _ in 0..512 {
        black_box(slot.process_frame([0.25, -0.25]));
    }
    assert_eq!(slot.service(&mut rx, 256), ServiceResult::Accepted);
    for _ in 0..512 {
        black_box(slot.process_frame([0.25, -0.25]));
    }
    black_box(slot.service(&mut rx, 256));
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
    assert!(tx.reclaim().is_some());
    assert_eq!(slot.live_buffer_bytes(), 0);
}

#[test]
fn hybrid_graph_transition_and_reset_do_not_allocate_or_free() {
    use reverb_hybrid::preview::{ErTailConfig, OuterRoute};
    check_graph_transition(OuterRoute::Parallel);
    check_graph_transition(OuterRoute::ErTail(ErTailConfig {
        start_ms: 1,
        end_ms: 60,
        fade_ms: 10,
        tail_delay_ms: 20,
    }));
}

fn check_graph_transition(route: reverb_hybrid::preview::OuterRoute) {
    use reverb_core::audio::{BusLayout, PrepareSpec};
    use reverb_engine::{Reverb, handoff::ownership_channel};
    use reverb_hybrid::IrRoute;
    use reverb_hybrid::preview::{PrepareLimits, PreviewConfig, PreviewSlot};
    use reverb_ir::{IrAsset, Mapping, ResampleGain};
    use reverb_presets::Settings;
    use std::sync::Arc;
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let settings = Settings::default();
    let mut dsp = Reverb::from_prepared(spec, settings.prepare(spec).unwrap(), 100.0).unwrap();
    let mut wet = settings.prepare(spec).unwrap();
    let c = PreviewConfig {
        route,
        ir_route: IrRoute::AOnly,
        slots: [
            Some(PreviewSlot {
                asset: Arc::new(
                    IrAsset::from_channels(48_000, vec![vec![0.001; 4096]], 4096).unwrap(),
                ),
                mapping: Mapping::MonoToStereo { left: 0, right: 0 },
                source: None,
                gain: 1.0,
            }),
            None,
        ],
        partitions: vec![16, 64, 256],
        resample_radius: 8,
        resample_gain: ResampleGain::Waveform,
        limits: PrepareLimits {
            max_ir_frames: 4096,
            max_buffer_bytes: 4 * 1024 * 1024,
        },
        max_work: 100_000,
        fdn_gain: 0.5,
        ir_gain: 0.5,
        retirement_fade_ms: None,
        embed_in_state: false,
        max_embedded_bytes: None,
        freeze_fdn: false,
        max_live_buffer_bytes: None,
        retirement_hold_ms: None,
    };
    c.install(spec, &mut wet).unwrap();
    let (mut control, mut audio) = ownership_channel();
    control.submit_latest(wet);
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    assert!(dsp.service_graph(&mut audio, 128));
    for _ in 0..512 {
        black_box(dsp.process_frame(0.25, -0.25));
    }
    assert!(!dsp.service_graph(&mut audio, 128));
    dsp.reset();
    assert_eq!(dsp.process_frame(0.0, 0.0), [0.0; 2]);
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
    assert!(control.reclaim().is_some());
}
