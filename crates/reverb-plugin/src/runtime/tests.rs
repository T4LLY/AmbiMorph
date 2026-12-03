use super::*;
use reverb_core::audio::BusLayout;
use reverb_core::freeze::{FreezeMode, FreezeSettings};
use reverb_parameters::DelayLines;

struct Harness {
    spec: PrepareSpec,
    graph: GraphState,
    telemetry: Telemetry,
    updates: ControlUpdates,
    control: ControlHandoff<PreparedUpdate>,
    audio: AudioHandoff<PreparedUpdate>,
    live: LiveEdit,
    engine: Reverb,
}

impl Harness {
    fn new() -> Self {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let graph = GraphState::default();
        let initial = graph.snapshot();
        let engine =
            Reverb::from_prepared(spec, initial.prepare(spec).unwrap(), initial.mix).unwrap();
        let (control, audio) = ownership_channel();
        Self {
            spec,
            graph,
            telemetry: Telemetry::default(),
            updates: ControlUpdates {
                accepted: initial,
                submitted: None,
            },
            control,
            audio,
            live: LiveEdit::default(),
            engine,
        }
    }

    fn tick(&mut self) {
        self.updates
            .tick(self.spec, &self.graph, &self.telemetry, &mut self.control);
    }

    fn service(&mut self, allow_start: bool) -> bool {
        service_audio(
            &self.graph,
            &mut self.live,
            &mut self.engine,
            &mut self.audio,
            2400,
            allow_start,
        )
    }

    fn request_lines(&self, lines: DelayLines, mix: f32) {
        let mut next = self.graph.snapshot();
        next.network.lines = lines;
        next.mix = mix;
        self.graph.replace(next);
    }

    fn request_mix(&self, mix: f32) {
        let current = self.graph.snapshot();
        let mut next = current.clone();
        next.mix = mix;
        assert!(self.graph.compare_replace(&current, next));
    }

    fn process(&mut self, frames: usize) {
        for _ in 0..frames {
            self.engine.process_frame(0.0, 0.0);
        }
    }
}

fn freeze_settings(mode: FreezeMode) -> FreezeSettings {
    FreezeSettings {
        mode,
        input_blend: 0.0,
        leakage: 0.0,
        evolution: 0.0,
        max_restore_gain: 1.0,
        transition_samples: 16,
    }
}

#[test]
fn freeze_withdraws_superseded_graph_and_mix_stays_live() {
    let mut h = Harness::new();
    h.engine
        .set_freeze(freeze_settings(FreezeMode::Static))
        .unwrap();
    h.process(16);
    assert!(h.engine.freeze_active());
    h.request_lines(DelayLines::Four, 80.0);
    h.tick();
    let first_revision = h.updates.submitted.as_ref().unwrap().1;
    assert!(!h.service(false));
    h.request_lines(DelayLines::Sixteen, 60.0);
    h.tick();
    assert_ne!(h.updates.submitted.as_ref().unwrap().1, first_revision);
    assert_eq!(h.graph.mix(), 30.0);
    let revision = h.graph.revision();
    h.request_mix(0.0);
    assert_eq!(h.graph.revision(), revision);
    // No control tick is needed to reach the Mix smoother.
    assert!(!h.service(false));
    h.process(960);
    assert_eq!(h.engine.process_frame(0.25, -0.5), [0.25, -0.5]);
    assert!(h.engine.freeze_active());
    assert_eq!(h.engine.network().line_count(), 8);
    h.engine
        .set_freeze(freeze_settings(FreezeMode::Off))
        .unwrap();
    h.process(16);
    assert!(h.service(true));
    assert_eq!(h.engine.network().line_count(), 16);
    assert_eq!(h.graph.mix(), 0.0);
    h.process(2400);
    h.service(true);
    h.tick();
    assert_eq!(h.graph.last_good(), h.graph.snapshot());
    assert!(!h.telemetry.graph_pending.load(Relaxed));
}

#[test]
fn audio_rejects_stale_envelope_before_control_can_withdraw_it() {
    let mut h = Harness::new();
    h.request_lines(DelayLines::Four, 80.0);
    h.tick();
    h.request_lines(DelayLines::Sixteen, 60.0);
    assert!(!h.service(true));
    assert_eq!(h.engine.network().line_count(), 8);
    assert_eq!(h.graph.mix(), 30.0);
    assert!(!h.service(true));
    h.tick();
    assert!(h.service(true));
    assert_eq!(h.engine.network().line_count(), 16);
    assert_eq!(h.graph.mix(), 60.0);
}

#[test]
fn started_transition_finishes_and_new_mix_is_not_rolled_back() {
    let mut h = Harness::new();
    h.request_lines(DelayLines::Four, 80.0);
    h.tick();
    assert!(h.service(true));
    assert_eq!(h.graph.mix(), 80.0);
    h.request_lines(DelayLines::Sixteen, 60.0);
    h.request_mix(0.0);
    h.tick();
    assert_eq!(
        h.updates.submitted.as_ref().unwrap().0.network.lines,
        DelayLines::Four
    );
    assert!(!h.service(true));
    h.process(960);
    assert_ne!(h.engine.transition_stage(), 0);
    assert_eq!(h.engine.process_frame(0.25, -0.5), [0.25, -0.5]);
    h.process(2400);
    assert!(!h.service(true));
    h.tick();
    assert!(h.service(true));
    assert_eq!(h.engine.network().line_count(), 16);
    assert_eq!(h.graph.mix(), 0.0);
}

#[test]
fn rejected_graph_preserves_latest_independent_mix() {
    let mut h = Harness::new();
    let mut invalid = h.graph.snapshot();
    invalid.pre_delay_ms = -1.0;
    invalid.mix = 80.0;
    h.graph.replace(invalid);
    assert_eq!(h.graph.mix(), 30.0);
    h.request_mix(12.0);
    h.tick();
    assert_eq!(h.graph.snapshot().pre_delay_ms, 0.0);
    assert_eq!(h.graph.snapshot().mix, 12.0);
    assert_eq!(h.graph.mix(), 12.0);
    assert_eq!(h.graph.last_good(), h.graph.snapshot());
    assert!(h.updates.submitted.is_none());
}

#[test]
fn restoring_active_graph_with_new_mix_does_not_wait_for_freeze() {
    let mut h = Harness::new();
    h.request_lines(DelayLines::Four, 80.0);
    h.tick();
    h.request_lines(DelayLines::Eight, 60.0);
    h.tick();
    assert!(h.updates.submitted.is_none());
    assert_eq!(h.graph.mix(), 60.0);
    assert!(!h.service(false));
    h.tick();
    assert_eq!(h.graph.last_good(), h.graph.snapshot());
}

#[test]
fn invalid_mix_cannot_invalidate_current_settings() {
    let h = Harness::new();
    let current = h.graph.snapshot();
    let mut invalid = current.clone();
    invalid.mix = f32::NAN;
    assert!(!h.graph.compare_replace(&current, invalid.clone()));
    h.graph.replace(invalid);
    assert_eq!(h.graph.snapshot(), current);
    assert_eq!(h.graph.mix(), current.mix);
    assert_eq!(h.graph.revision(), 0);
}
