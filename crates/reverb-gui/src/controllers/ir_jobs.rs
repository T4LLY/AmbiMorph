//! Offline IR jobs on a worker thread with progress and cancellation.
//! Dropping a job cancels it; results of cancelled jobs are discarded by
//! the caller so the previous preview is retained.
use reverb_ir::offline::{Job, JobControl, Limits};
use std::sync::{Arc, Mutex, PoisonError};

type Slot<T> = Arc<Mutex<Option<Result<T, String>>>>;

pub(crate) struct IrJob<T> {
    pub label: String,
    control: Arc<JobControl>,
    completion: Slot<T>,
}

impl<T: Send + 'static> IrJob<T> {
    pub fn spawn(
        label: impl Into<String>,
        limits: Limits,
        work: impl FnOnce(&mut Job<'_>) -> Result<T, String> + Send + 'static,
    ) -> Result<Self, String> {
        let control = Arc::new(JobControl::default());
        let completion: Slot<T> = Arc::new(Mutex::new(None));
        let worker_control = Arc::clone(&control);
        let worker_completion = Arc::clone(&completion);
        std::thread::Builder::new()
            .name("ambimorph-ir-preview".into())
            .spawn(move || {
                let mut job = Job::new(limits, &worker_control);
                let result = work(&mut job);
                *worker_completion
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some(result);
            })
            .map_err(|e| format!("Could not start IR worker: {e}"))?;
        Ok(Self {
            label: label.into(),
            control,
            completion,
        })
    }
}

impl<T> IrJob<T> {
    /// Finished result, or `None` while running.
    pub fn poll(&self) -> Option<Result<T, String>> {
        self.completion
            .try_lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }
    pub fn cancel(&self) {
        self.control.cancel();
    }
    pub fn cancelled(&self) -> bool {
        self.control.is_cancelled()
    }
    /// Completed work units (operation estimates, not a percentage).
    pub fn progress(&self) -> u64 {
        self.control.completed()
    }
}

impl<T> Drop for IrJob<T> {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

/// Formats offline errors for display.
pub(crate) fn describe(error: impl std::fmt::Debug) -> String {
    let text = format!("{error:?}");
    match text.as_str() {
        "ResourceLimit" => {
            "Resource limit reached (raise the explicit limits or shorten the IR)".into()
        }
        "Cancelled" => "Cancelled".into(),
        "Incompatible" => "Incompatible input (sample rate, channels, version or source ID)".into(),
        "InvalidParameter" => "Invalid parameter".into(),
        "Unmeasurable" => "A band is unmeasurable with the given analysis settings".into(),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn job_completes_and_reports_progress() {
        let limits = Limits {
            max_frames: 10,
            max_work: 100,
        };
        let job = IrJob::spawn("count", limits, |job| {
            job.step(5).map_err(describe)?;
            Ok(42)
        })
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let result = loop {
            if let Some(result) = job.poll() {
                break result;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        };
        assert_eq!(result, Ok(42));
        assert_eq!(job.progress(), 5);
        assert!(describe(reverb_ir::offline::OfflineError::ResourceLimit).contains("limit"));
    }
}
