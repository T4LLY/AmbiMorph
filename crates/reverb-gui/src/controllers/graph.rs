//! Off-GUI-thread validation of structural edits (design.md §3).
//!
//! Only the latest request is kept; each carries a generation so stale
//! completions can never overwrite newer edits. Validation prepares the
//! candidate graph and drops it; nothing here touches the audio callback.
use reverb_core::audio::PrepareSpec;
use reverb_presets::Settings;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

type Outcome = (u64, Result<(), String>);

#[derive(Default)]
struct State {
    request: Option<(u64, Box<Settings>, PrepareSpec)>,
    result: Option<Outcome>,
    busy: bool,
    stop: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

#[derive(Default)]
pub(crate) struct Validator {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    spawn_error: Option<String>,
}

impl Validator {
    /// Replaces any queued request. The worker thread starts lazily.
    pub fn request(&mut self, generation: u64, settings: Settings, spec: PrepareSpec) {
        if self.worker.is_none() && self.spawn_error.is_none() {
            let shared = Arc::clone(&self.shared);
            match std::thread::Builder::new()
                .name("ambimorph-editor-validate".into())
                .spawn(move || run(&shared))
            {
                Ok(handle) => self.worker = Some(handle),
                Err(error) => self.spawn_error = Some(format!("Validation worker: {error}")),
            }
        }
        if let Some(error) = &self.spawn_error {
            let mut state = lock(&self.shared);
            state.result = Some((generation, Err(error.clone())));
            return;
        }
        let mut state = lock(&self.shared);
        state.request = Some((generation, Box::new(settings), spec));
        drop(state);
        self.shared.wake.notify_one();
    }

    /// Takes a finished result, if any.
    pub fn poll(&self) -> Option<Outcome> {
        lock(&self.shared).result.take()
    }

    /// True while a request is queued or being prepared.
    pub fn busy(&self) -> bool {
        let state = lock(&self.shared);
        state.busy || state.request.is_some()
    }
}

impl Drop for Validator {
    fn drop(&mut self) {
        lock(&self.shared).stop = true;
        self.shared.wake.notify_all();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn lock(shared: &Shared) -> std::sync::MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(shared: &Shared) {
    loop {
        let (generation, settings, spec) = {
            let mut state = lock(shared);
            loop {
                if state.stop {
                    return;
                }
                if let Some(request) = state.request.take() {
                    state.busy = true;
                    break request;
                }
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        };
        let outcome = settings.prepare(spec).map(drop);
        let mut state = lock(shared);
        state.busy = false;
        state.result = Some((generation, outcome));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;
    use std::time::{Duration, Instant};

    fn wait(validator: &Validator) -> Outcome {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(outcome) = validator.poll() {
                return outcome;
            }
            assert!(Instant::now() < deadline, "validation timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn reports_generation_and_errors() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let mut validator = Validator::default();
        validator.request(7, Settings::default(), spec);
        assert_eq!(wait(&validator), (7, Ok(())));
        let mut invalid = Settings::default();
        invalid.decay.seconds = -1.0;
        validator.request(8, invalid, spec);
        let (generation, result) = wait(&validator);
        assert_eq!(generation, 8);
        assert!(result.is_err());
        assert!(!validator.busy());
    }
}
