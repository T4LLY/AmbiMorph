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

#[test]
fn graph_handoff_and_reclamation_do_not_allocate_or_free_on_audio() {
    use reverb_engine::{
        Reverb, handoff::ownership_channel, preview::preview_config, transition::PreparedWet,
    };
    use reverb_parameters::{DelayLines, DiffusionEngine};
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let cfg = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let other = preview_config(spec, DelayLines::Four, DiffusionEngine::AllPass).unwrap();
    let mut engine = Reverb::prepare(spec, &cfg, 30.0).unwrap();
    let (mut control, mut audio) = ownership_channel();
    control.submit_latest(PreparedWet::prepare(spec, &other).unwrap());
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    assert!(engine.service_graph(&mut audio, 128));
    for _ in 0..512 {
        black_box(engine.process_frame(0.25, -0.25));
    }
    assert!(!engine.service_graph(&mut audio, 128));
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
    assert!(control.reclaim().is_some());
}

#[test]
fn chain_handoff_with_block_effect_does_not_allocate_or_free_on_audio() {
    use reverb_core::chain::{ModuleSlot, PreparedChain};
    use reverb_effects::Effect;
    use reverb_engine::{
        Reverb, chains::ChainEdit, handoff::ownership_channel, preview::preview_config,
    };
    use reverb_parameters::{DelayLines, DiffusionEngine};
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let cfg = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let mut engine = Reverb::prepare(spec, &cfg, 30.0).unwrap();
    let effect = Effect::SpectralBlur {
        block: 128,
        radius: 4,
    };
    let chain = PreparedChain::prepare(
        spec,
        &[ModuleSlot {
            definition: &effect,
            mix: 1.0,
            bypass: false,
        }],
        1.0,
        false,
    )
    .unwrap();
    let (mut control, mut audio) = ownership_channel();
    let mut edit = ChainEdit::new(0);
    control.submit_latest(Box::new(chain));
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    assert!(edit.service(engine.network_mut(), &mut audio, 240));
    for _ in 0..8192 {
        black_box(engine.process_frame(0.25, -0.25));
    }
    assert!(!edit.service(engine.network_mut(), &mut audio, 240));
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
    assert!(control.reclaim().is_some());
}

#[test]
fn main_dual_tank_transition_does_not_allocate_or_free_on_audio() {
    use reverb_core::wet::SecondaryTankConfig;
    use reverb_engine::{
        Reverb, handoff::ownership_channel, preview::preview_config, transition::PreparedWet,
    };
    use reverb_parameters::{DelayLines, DiffusionEngine};
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let cfg = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let mut dual = cfg.clone();
    dual.secondary = Some(SecondaryTankConfig {
        network: cfg.network.clone(),
        balance: 0.5,
    });
    let mut engine = Reverb::prepare(spec, &cfg, 30.0).unwrap();
    let (mut control, mut audio) = ownership_channel();
    control.submit_latest(PreparedWet::prepare(spec, &dual).unwrap());
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    assert!(engine.service_graph(&mut audio, 128));
    for _ in 0..4096 {
        black_box(engine.process_frame(0.25, -0.25));
    }
    assert!(!engine.service_graph(&mut audio, 128));
    engine.reset();
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
    assert!(control.reclaim().is_some());
    assert!(engine.secondary_network().is_some());
}

#[test]
fn dual_freeze_rejects_both_when_secondary_is_incompatible() {
    use reverb_core::freeze::{FreezeError, FreezeMode, FreezeSettings};
    use reverb_core::wet::SecondaryTankConfig;
    use reverb_engine::{Reverb, preview::preview_config};
    use reverb_parameters::{DelayLines, DiffusionEngine};
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let mut cfg = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let other = preview_config(spec, DelayLines::Eight, DiffusionEngine::AllPass).unwrap();
    cfg.secondary = Some(SecondaryTankConfig {
        network: other.network,
        balance: 0.5,
    });
    let mut engine = Reverb::prepare(spec, &cfg, 100.0).unwrap();
    assert_eq!(
        engine.set_freeze(FreezeSettings {
            mode: FreezeMode::Static,
            input_blend: 0.0,
            leakage: 0.0,
            evolution: 0.0,
            max_restore_gain: 1.0,
            transition_samples: 16,
        }),
        Err(FreezeError::UnsupportedNetwork)
    );
    assert!(!engine.network().freeze_active());
    assert!(!engine.secondary_network().unwrap().freeze_active());
}

#[test]
fn shared_modulation_process_tempo_and_reset_do_not_allocate_or_free() {
    use reverb_engine::Reverb;
    use reverb_engine::chains::ChainAssignments;
    use reverb_engine::modulation::{ModulationConfig, Route, SourceConfig, Target};
    use reverb_engine::preview::preview_config;
    use reverb_engine::transition::PreparedWet;
    use reverb_parameters::{DelayLines, DiffusionEngine};
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
    let config = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let mut wet = PreparedWet::prepare(spec, &config).unwrap();
    let modulation = ModulationConfig {
        sources: vec![SourceConfig {
            tempo_sync: true,
            ..SourceConfig::default()
        }],
        routes: vec![Route {
            source: 0,
            target: Target::WetWidth,
            depth: 0.8,
            bypass: false,
        }],
    };
    wet.install_modulation(spec, &ChainAssignments::default(), &modulation)
        .unwrap();
    let mut engine = Reverb::from_prepared(spec, wet, 100.0).unwrap();
    OPERATIONS.with(|counter| counter.set(0));
    TRACKING.with(|flag| flag.set(true));
    for i in 0..8192 {
        if i % 128 == 0 {
            engine.set_host_tempo(if i % 256 == 0 { Some(123.0) } else { None });
            engine.set_modulation_depth(if i % 256 == 0 { 100.0 } else { 0.0 });
        }
        black_box(engine.process_frame(0.25, -0.25));
    }
    engine.reset();
    TRACKING.with(|flag| flag.set(false));
    assert_eq!(OPERATIONS.with(Cell::get), 0);
}
