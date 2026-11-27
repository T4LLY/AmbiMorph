use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hint::black_box;

use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::PassThrough;
use reverb_engine::control::control_channel;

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
fn processing_and_copy_channel_do_not_allocate_or_free() {
    let mut engine =
        PassThrough::new(PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap());
    let (mut tx, mut rx) = control_channel::<8>();
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    for i in 0..4096 {
        if i % 128 == 0 {
            engine.set_output_gain_db(if i % 256 == 0 { -6.0 } else { 0.0 });
        }
        black_box(engine.process_frame(0.25, -0.25));
        black_box(tx.try_send(i)).unwrap();
        let _ = black_box(rx.receive_latest());
    }
    engine.reset();
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
}

#[test]
fn prepared_reverb_callback_does_not_allocate_or_free() {
    use reverb_engine::Reverb;
    use reverb_engine::preview::preview_config;
    use reverb_parameters::{DelayLines, DiffusionEngine};
    for engine in [
        DiffusionEngine::Matrix,
        DiffusionEngine::AllPass,
        DiffusionEngine::Scattering,
    ] {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let config = preview_config(spec, DelayLines::Sixteen, engine).unwrap();
        let mut reverb = Reverb::prepare(spec, &config, 30.0).unwrap();
        OPERATIONS.with(|counter| counter.set(0));
        TRACKING.with(|flag| flag.set(true));
        for i in 0..8192 {
            if i % 128 == 0 {
                reverb.set_mix(if i % 256 == 0 { 30.0 } else { 70.0 });
            }
            black_box(reverb.process_frame(0.25, -0.25));
        }
        reverb.reset();
        TRACKING.with(|flag| flag.set(false));
        assert_eq!(OPERATIONS.with(Cell::get), 0);
    }
}
