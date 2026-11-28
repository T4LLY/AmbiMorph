//! Host control-side worker; only prepared ownership and atomics reach audio.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use reverb_core::audio::PrepareSpec;
use reverb_engine::handoff::{AudioHandoff, ownership_channel};
use reverb_engine::live::PreparedUpdate;
use reverb_presets::Settings;

use crate::parameters::HostParameters;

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
                let mut accepted = initial;
                let mut submitted: Option<Settings> = None;
                while !worker_stop.load(Relaxed) {
                    if let Some(done) = control.reclaim()
                        && let Some(next) = submitted.take()
                    {
                        if done.applied {
                            accepted = next;
                            telemetry
                                .hybrid_active
                                .store(accepted.hybrid.is_some(), Relaxed);
                            params.graph.accept(&accepted);
                            params.graph.set_message("Settings applied.".into());
                        } else {
                            params.graph.reject_if_current(
                                &next,
                                &accepted,
                                "DSP rejected the update; previous settings retained.".into(),
                            );
                        }
                        telemetry.graph_pending.store(false, Relaxed);
                    }
                    if submitted.is_none() {
                        let next = params.graph.snapshot();
                        if next != accepted {
                            telemetry.graph_pending.store(true, Relaxed);
                            let result = next.prepare_update(&accepted, spec);
                            if params.graph.snapshot() == next {
                                match result {
                                    Ok(prepared) => {
                                        control.submit_latest(prepared);
                                        submitted = Some(next);
                                    }
                                    Err(error) => {
                                        params.graph.reject_if_current(&next, &accepted, error);
                                    }
                                }
                            }
                            if submitted.is_none() {
                                telemetry.graph_pending.store(false, Relaxed);
                            }
                        }
                    }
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
