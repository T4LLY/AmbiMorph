use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::chain::{ModuleSlot, PreparedChain};
use reverb_core::freeze::{FreezeError, FreezeMode, FreezeSettings};
use reverb_core::module::{
    FreezeCompatibility, GainEvidence, ModuleDefinition, ModuleParameter, PrepareError,
    PreparedInfo, PreparedModule,
};
use reverb_core::network::Network;
use reverb_core::stability::Fault;
use reverb_effects::Effect;
use reverb_engine::Reverb;
use reverb_engine::chains::{ChainAssignments, ChainDefinition, EffectSlot};
use reverb_engine::handoff::ownership_channel;
use reverb_engine::preview::preview_config;
use reverb_engine::transition::PreparedWet;
use reverb_parameters::{DelayLines, DiffusionEngine};

fn spec() -> PrepareSpec {
    PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
}
fn network(mode: DiffusionEngine) -> Network {
    let config = preview_config(spec(), DelayLines::Eight, mode).unwrap();
    Network::prepare(spec(), &config.network).unwrap()
}
fn settings(mode: FreezeMode) -> FreezeSettings {
    FreezeSettings {
        mode,
        input_blend: 0.0,
        leakage: 0.0,
        evolution: 0.0004,
        max_restore_gain: 2.0,
        transition_samples: 480,
    }
}

#[test]
fn chain_instances_are_independent_and_bypass_skips_processing() {
    let effect = Effect::AllPass {
        samples: 8,
        coefficient: 0.0,
    };
    let definition = ChainDefinition {
        modules: vec![EffectSlot {
            effect,
            mix: 1.0,
            bypass: false,
        }],
        mix: 1.0,
        bypass: false,
    };
    let mut a = definition.prepare(spec()).unwrap();
    let mut b = definition.prepare(spec()).unwrap();
    a.process(1.0);
    b.process(0.0);
    for _ in 0..7 {
        a.process(0.0);
        b.process(0.0);
    }
    assert!(a.process(0.0) > 0.99);
    assert_eq!(b.process(0.0), 0.0);
    let mut bypass = definition;
    bypass.modules[0].bypass = true;
    let mut c = bypass.prepare(spec()).unwrap();
    assert_eq!(c.active_modules(), 0);
    assert_eq!(c.process(0.25), 0.25);
}

#[test]
fn invalid_assignment_is_transactional_and_local_transition_preserves_other_lines() {
    let mut n = network(DiffusionEngine::Matrix);
    let mut assign = ChainAssignments::default();
    assign.definitions.push(ChainDefinition {
        modules: vec![EffectSlot {
            effect: Effect::AllPass {
                samples: 17,
                coefficient: 0.5,
            },
            mix: 0.6,
            bypass: false,
        }],
        mix: 1.0,
        bypass: false,
    });
    assign.lines[0] = Some(0);
    assign.lines[1] = Some(1);
    assert!(assign.install(spec(), &mut n).is_err());
    assert_eq!(n.active_modules(), 0);
    assign.lines[1] = Some(0);
    assign.install(spec(), &mut n).unwrap();
    assert_eq!(n.active_modules(), 2);
    n.process([1.0, 0.0]);
    let mut next = Some(Box::new(
        PreparedChain::prepare(spec(), &[], 1.0, false).unwrap(),
    ));
    assert!(n.replace_chain(0, &mut next, 240));
    assert!(next.is_none());
    assert!(n.reclaim_chain(0).is_none());
    for _ in 0..240 {
        n.process([0.0; 2]);
    }
    assert_eq!(n.active_modules(), 1);
    assert_eq!(n.reclaim_chain(0).unwrap().active_modules(), 1);
    assert!(!n.faulted());
}

#[test]
fn freeze_preserves_energy_with_bounded_input_and_releases() {
    for mode in [FreezeMode::Static, FreezeMode::Dynamic] {
        let mut n = network(DiffusionEngine::Matrix);
        for i in 0..12000 {
            n.process(if i == 0 { [0.5, 0.3] } else { [0.0; 2] });
        }
        n.set_freeze(settings(mode)).unwrap();
        for _ in 0..480 {
            n.process([0.0; 2]);
        }
        let before = n.stored_main_energy();
        assert!(before > 0.0);
        for _ in 0..48_000 {
            n.process([0.4, 0.4]);
        }
        assert!((n.stored_main_energy() / before - 1.0).abs() < 0.01);
        assert!(!n.faulted());
        n.set_freeze(settings(FreezeMode::Off)).unwrap();
        for _ in 0..48_000 {
            n.process([0.0; 2]);
        }
        assert_eq!(n.freeze_amount(), 0.0);
        assert!(n.stored_main_energy() < before * 0.5);
    }
    let mut other = network(DiffusionEngine::Scattering);
    assert_eq!(
        other.set_freeze(settings(FreezeMode::Static)),
        Err(FreezeError::UnsupportedNetwork)
    );
}

#[test]
fn dynamic_freeze_cannot_create_energy_from_silence() {
    let mut n = network(DiffusionEngine::Matrix);
    let effect = Effect::RingModulation { hz: 100.0 };
    let chain = PreparedChain::prepare(
        spec(),
        &[ModuleSlot {
            definition: &effect,
            mix: 0.25,
            bypass: false,
        }],
        1.0,
        false,
    )
    .unwrap();
    n.install_initial_chain(0, chain).unwrap();
    assert_eq!(
        n.set_freeze(settings(FreezeMode::Static)),
        Err(FreezeError::IncompatibleChain)
    );
    let mut dynamic = settings(FreezeMode::Dynamic);
    dynamic.input_blend = 1.0;
    dynamic.transition_samples = 1;
    n.set_freeze(dynamic).unwrap();
    for _ in 0..12000 {
        assert_eq!(n.process([1.0, 1.0]), [0.0; 2]);
    }
    assert_eq!(n.stored_main_energy(), 0.0);
    assert!(!n.faulted());
}

struct Unverified(bool);
struct FaultModule;
impl PreparedModule for FaultModule {
    fn info(&self) -> PreparedInfo {
        PreparedInfo {
            memory_bytes: 0,
            internal_delay_samples: 0,
            additional_path_delay_samples: 0,
            gain_evidence: GainEvidence::SampleContractive,
            freeze: FreezeCompatibility::Unsupported,
            can_migrate_state: false,
        }
    }
    fn reset(&mut self) {}
    fn process(&mut self, _x: f32) -> f32 {
        f32::NAN
    }
}
struct MissingEvidence;
impl PreparedModule for MissingEvidence {
    fn info(&self) -> PreparedInfo {
        PreparedInfo {
            gain_evidence: GainEvidence::Unverified,
            ..FaultModule.info()
        }
    }
    fn reset(&mut self) {}
    fn process(&mut self, x: f32) -> f32 {
        x
    }
}
impl ModuleDefinition for Unverified {
    fn id(&self) -> &'static str {
        "fault-fixture"
    }
    fn parameters(&self) -> &'static [ModuleParameter] {
        &[]
    }
    fn prepare(&self, _spec: PrepareSpec) -> Result<Box<dyn PreparedModule>, PrepareError> {
        if self.0 {
            Ok(Box::new(FaultModule))
        } else {
            Ok(Box::new(MissingEvidence))
        }
    }
}

#[test]
fn unknown_gain_is_rejected_and_nonfinite_loop_fault_is_latched() {
    let fixture = Unverified(false);
    assert!(matches!(
        PreparedChain::prepare(
            spec(),
            &[ModuleSlot {
                definition: &fixture,
                mix: 1.0,
                bypass: false
            }],
            1.0,
            false
        ),
        Err(PrepareError::UnverifiedSafety)
    ));
    let mut n = network(DiffusionEngine::Matrix);
    let fixture = Unverified(true);
    let c = PreparedChain::prepare(
        spec(),
        &[ModuleSlot {
            definition: &fixture,
            mix: 1.0,
            bypass: false,
        }],
        1.0,
        false,
    )
    .unwrap();
    n.install_initial_chain(0, c).unwrap();
    assert_eq!(n.process([1.0, 1.0]), [0.0; 2]);
    assert_eq!(n.fault(), Some(Fault::NonFinite));
    assert_eq!(n.process([1.0, 1.0]), [0.0; 2]);
    n.reset();
    assert!(!n.faulted());
    let mut healthy = network(DiffusionEngine::Matrix);
    assert!(healthy.set_energy_limit(Some(0.1)));
    healthy.process([1.0, 1.0]);
    assert_eq!(healthy.fault(), Some(Fault::EnergyEnvelope));
}

#[test]
fn graph_queue_coalesces_and_reclaims_only_after_transition() {
    let cfg = preview_config(spec(), DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let mut reverb = Reverb::prepare(spec(), &cfg, 0.0).unwrap();
    let (mut control, mut audio) = ownership_channel();
    for (lines, mode) in [
        (DelayLines::Four, DiffusionEngine::AllPass),
        (DelayLines::Sixteen, DiffusionEngine::Scattering),
    ] {
        let cfg = preview_config(spec(), lines, mode).unwrap();
        control.submit_latest(PreparedWet::prepare(spec(), &cfg).unwrap());
    }
    assert!(reverb.service_graph(&mut audio, 128));
    assert_eq!(reverb.network().line_count(), 16);
    assert!(control.reclaim().is_none());
    for _ in 0..128 {
        assert_eq!(reverb.process_frame(0.25, -0.5), [0.25, -0.5]);
    }
    assert!(!reverb.service_graph(&mut audio, 128));
    assert_eq!(control.reclaim().unwrap().network().line_count(), 8);
}
