//! Host control-side worker; only prepared ownership and atomics reach audio.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use reverb_core::audio::PrepareSpec;
use reverb_engine::Reverb;
use reverb_engine::handoff::{AudioHandoff, ControlHandoff, ownership_channel};
use reverb_engine::live::{LiveEdit, PreparedUpdate};
use reverb_presets::Settings;

use crate::parameters::{GraphState, HostParameters};

#[derive(Default)]
pub struct Telemetry {
    pub rate: AtomicU32,
    /// Host maximum block size and bus layout, for editor display/validation.
    pub max_block: AtomicU32,
    pub mono: AtomicBool,
    pub load: AtomicU32,
    pub peak: AtomicU32,
    pub mean: AtomicU32,
    pub p99: AtomicU32,
    pub overloads: AtomicU64,
    window: LoadWindow,
    pub modules: AtomicU32,
    pub memory: AtomicU64,
    pub compensation: AtomicU32,
    pub fault: AtomicBool,
    pub graph_pending: AtomicBool,
    pub freeze_request: AtomicU32,
    pub freeze_status: AtomicU32,
    pub measure: AtomicBool,
    pub hybrid_active: AtomicBool,
    pub(crate) meters: crate::meters::Meters,
    pub transition_stage: AtomicU32,
    pub modulation_values: [AtomicU32; reverb_engine::modulation::MAX_SOURCES],
    pub modulation_mask: AtomicU32,
}

const LOAD_WINDOW: usize = 128;
struct LoadWindow {
    slots: [AtomicU32; LOAD_WINDOW],
    written: AtomicU64,
}
impl Default for LoadWindow {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| AtomicU32::new(0)),
            written: AtomicU64::new(0),
        }
    }
}
impl Telemetry {
    pub fn reset_load(&self) {
        self.window.written.store(0, Relaxed);
        self.load.store(0, Relaxed);
        self.peak.store(0, Relaxed);
        self.mean.store(0, Relaxed);
        self.p99.store(0, Relaxed);
        self.overloads.store(0, Relaxed);
    }
    pub fn record_load(&self, load: f32) {
        let n = self.window.written.load(Relaxed);
        self.window.slots[n as usize % LOAD_WINDOW].store(load.to_bits(), Relaxed);
        self.window
            .written
            .store(n.wrapping_add(1), std::sync::atomic::Ordering::Release);
        self.load.store(load.to_bits(), Relaxed);
        self.peak.fetch_max(load.to_bits(), Relaxed);
        if load > 1.0 {
            self.overloads.fetch_add(1, Relaxed);
        }
    }
    fn summarize_load(&self) {
        if !self.measure.load(Relaxed) {
            return;
        }
        let n = self
            .window
            .written
            .load(std::sync::atomic::Ordering::Acquire)
            .min(LOAD_WINDOW as u64) as usize;
        if n == 0 {
            return;
        }
        let mut values = [0.0; LOAD_WINDOW];
        for (dst, slot) in values.iter_mut().zip(&self.window.slots).take(n) {
            *dst = f32::from_bits(slot.load(Relaxed));
        }
        let values = &mut values[..n];
        values.sort_by(f32::total_cmp);
        self.mean
            .store((values.iter().sum::<f32>() / n as f32).to_bits(), Relaxed);
        self.p99
            .store(values[(99 * n).div_ceil(100) - 1].to_bits(), Relaxed);
    }
}

/// Single in-flight graph transaction, with withdrawal before audio takes it.
struct ControlUpdates {
    accepted: Settings,
    submitted: Option<(Settings, u64)>,
}

impl ControlUpdates {
    fn tick(
        &mut self,
        spec: PrepareSpec,
        graph: &GraphState,
        telemetry: &Telemetry,
        control: &mut ControlHandoff<PreparedUpdate>,
    ) {
        if let Some(done) = control.reclaim()
            && let Some((next, revision)) = self.submitted.take()
        {
            if done.applied {
                self.accepted = next;
                self.accepted.mix = graph.mix();
                telemetry
                    .hybrid_active
                    .store(self.accepted.hybrid.is_some(), Relaxed);
                graph.accept(&self.accepted);
                if graph.revision() == revision {
                    graph.set_message("Settings applied.".into());
                }
            } else {
                graph.reject_if_current(
                    revision,
                    &self.accepted,
                    "DSP rejected the update; previous settings retained.".into(),
                );
            }
        }
        // If audio has not taken the envelope, reclaim it even
        // during Freeze. Otherwise wait for its normal retirement.
        if self
            .submitted
            .as_ref()
            .is_some_and(|(_, revision)| *revision != graph.revision())
            && control.cancel_pending().is_some()
        {
            self.submitted = None;
        }
        let mix = graph.mix();
        if self.accepted.mix != mix {
            self.accepted.mix = mix;
            graph.accept(&self.accepted);
        }
        if self.submitted.is_none() {
            let (next, revision, mix_token) = graph.snapshot_versioned();
            if next != self.accepted {
                telemetry.graph_pending.store(true, Relaxed);
                if next.same_graph(&self.accepted) {
                    // A structural request reverted to the active graph may
                    // still carry a different Mix; no graph allocation needed.
                    graph.commit_mix_if_current(revision, mix_token, next.mix);
                } else {
                    let result = next.prepare_update(&self.accepted, spec);
                    if graph.revision() == revision {
                        match result {
                            Ok(mut prepared) => {
                                prepared.revision = revision;
                                prepared.mix_token = mix_token;
                                control.submit_latest(prepared);
                                self.submitted = Some((next, revision));
                            }
                            Err(error) => {
                                graph.reject_if_current(revision, &self.accepted, error);
                            }
                        }
                    }
                }
            }
        }
        telemetry
            .graph_pending
            .store(self.submitted.is_some(), Relaxed);
    }
}

/// Audio block boundary: structural changes keep their ownership/Freeze gates;
/// the independent scalar lane always reaches the existing Mix smoother.
pub fn service_audio(
    graph: &GraphState,
    live_edit: &mut LiveEdit,
    engine: &mut Reverb,
    audio: &mut AudioHandoff<PreparedUpdate>,
    samples: u32,
    allow_start: bool,
) -> bool {
    let started = live_edit.service_with(
        engine,
        audio,
        samples,
        allow_start,
        |update| graph.revision() == update.revision,
        |_, update| graph.commit_prepared_mix(update.mix_token, update.mix),
    );
    engine.set_mix(graph.mix());
    started
}

pub struct Runtime {
    pub audio: AudioHandoff<PreparedUpdate>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}
impl Runtime {
    pub fn start(
        spec: PrepareSpec,
        params: Arc<HostParameters>,
        telemetry: Arc<Telemetry>,
        initial: Settings,
    ) -> std::io::Result<Self> {
        let (mut control, audio) = ownership_channel::<PreparedUpdate>();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        let worker = thread::Builder::new()
            .name("AmbiMorph control".into())
            .spawn(move || {
                let mut updates = ControlUpdates {
                    accepted: initial,
                    submitted: None,
                };
                while !worker_stop.load(Relaxed) {
                    updates.tick(spec, &params.graph, &telemetry, &mut control);
                    telemetry.summarize_load();
                    thread::sleep(Duration::from_millis(20));
                }
                drop(control.reclaim());
            })?;
        Ok(Self {
            audio,
            stop,
            worker: Some(worker),
        })
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests;
