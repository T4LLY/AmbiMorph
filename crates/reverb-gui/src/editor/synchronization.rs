//! Apply-free settings synchronization (design.md §3).
//!
//! * Continuous: only Mix differs → scalar range check on the GUI thread,
//!   committed every frame and smoothed by the existing Mix update path.
//! * Structural: anything else → after the gesture ends and the draft has
//!   been still for `SETTLE_SECONDS`, the validation worker prepares the
//!   candidate. Only a successful result for the latest generation that
//!   still equals the draft is committed.
//! * External host changes win over uncommitted edits.
use super::actions::Actions;
use crate::controllers::graph::Validator;
use crate::controllers::history::OperationHistory;
use reverb_core::audio::PrepareSpec;
use reverb_parameters::ScalarId;
use reverb_presets::Settings;

pub(crate) const SETTLE_SECONDS: f64 = 0.15;
/// A commit the host never reflects is abandoned after this time.
const COMMIT_TIMEOUT_SECONDS: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChangeClass {
    None,
    Continuous,
    Structural,
}

pub(crate) fn classify(draft: &Settings, reference: &Settings) -> ChangeClass {
    if draft == reference {
        return ChangeClass::None;
    }
    let mut without_mix = draft.clone();
    without_mix.mix = reference.mix;
    if &without_mix == reference {
        ChangeClass::Continuous
    } else {
        ChangeClass::Structural
    }
}

/// User-visible synchronization state for the status bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Draft equals the audio-side configuration.
    Active,
    /// Edited, waiting for the gesture to finish.
    Editing,
    /// Validation worker is preparing the candidate.
    Validating,
    /// Written to the host; the control worker has not reported it yet.
    Committing,
    /// The control worker is preparing or waiting (e.g. for Freeze release).
    Queued,
    /// Validation failed; draft kept, host configuration unchanged.
    Rejected,
}

pub(crate) struct Sync {
    pub draft: Settings,
    host: Settings,
    initialized: bool,
    last_commit: Option<(Settings, f64)>,
    previous_draft: Settings,
    changed_at: f64,
    generation: u64,
    requested: Option<(u64, Settings)>,
    rejected: Option<Settings>,
    apply_requested: bool,
    pub error: String,
    pub notice: String,
}

impl Default for Sync {
    fn default() -> Self {
        Self {
            draft: Settings::default(),
            host: Settings::default(),
            initialized: false,
            last_commit: None,
            previous_draft: Settings::default(),
            changed_at: 0.0,
            generation: 0,
            requested: None,
            rejected: None,
            apply_requested: false,
            error: String::new(),
            notice: String::new(),
        }
    }
}

impl Sync {
    /// The configuration the host has (or is about to have after our commit).
    pub fn reference(&self) -> &Settings {
        self.last_commit.as_ref().map_or(&self.host, |(s, _)| s)
    }

    pub fn has_local_edits(&self) -> bool {
        &self.draft != self.reference()
    }

    /// Call first in every frame with the host's current graph settings.
    pub fn observe_host(&mut self, host: &Settings) {
        if !self.initialized {
            self.initialized = true;
            self.host = host.clone();
            self.draft = host.clone();
            self.previous_draft = host.clone();
            return;
        }
        if *host == self.host {
            return;
        }
        let own = self.last_commit.as_ref().is_some_and(|(s, _)| s == host);
        let had_local_edits = self.has_local_edits();
        self.host = host.clone();
        self.last_commit = None;
        if own {
            return;
        }
        // External change (state restore, host preset, worker rejection):
        // the host wins over uncommitted edits.
        if had_local_edits && self.draft != *host {
            self.notice =
                "Host settings changed; the unapplied editor change was discarded.".into();
        }
        self.draft = host.clone();
        self.previous_draft = host.clone();
        self.requested = None;
        self.rejected = None;
        self.error.clear();
    }

    /// Applies a finished validation result.
    pub fn poll(
        &mut self,
        validator: &Validator,
        history: &mut OperationHistory,
        now: f64,
        pointer_down: bool,
        actions: &mut Actions,
    ) {
        let Some((generation, result)) = validator.poll() else {
            return;
        };
        let Some((_, candidate)) = self.requested.take_if(|(g, _)| *g == generation) else {
            return; // Stale generation: a newer edit superseded it.
        };
        match result {
            Ok(()) if candidate == self.draft => {
                self.commit(candidate, history, now, pointer_down, actions);
            }
            Ok(()) => {} // The draft moved on; the newer edit will be requested.
            Err(error) if candidate == self.draft => {
                self.error = error;
                self.rejected = Some(candidate);
            }
            Err(_) => {}
        }
    }

    fn commit(
        &mut self,
        settings: Settings,
        history: &mut OperationHistory,
        now: f64,
        in_gesture: bool,
        actions: &mut Actions,
    ) {
        history.record(&self.reference().clone(), in_gesture);
        self.last_commit = Some((settings.clone(), now));
        actions.settings = Some(settings);
        self.error.clear();
        self.rejected = None;
    }

    /// Immediate commit of an already validated configuration (Undo/Redo,
    /// A/B, presets). `record` adds a history entry.
    pub fn commit_now(
        &mut self,
        settings: Settings,
        history: Option<&mut OperationHistory>,
        now: f64,
        actions: &mut Actions,
    ) {
        if let Some(history) = history {
            history.record(&self.reference().clone(), false);
        }
        self.draft = settings.clone();
        self.previous_draft = settings.clone();
        self.requested = None;
        self.rejected = None;
        self.last_commit = Some((settings.clone(), now));
        actions.settings = Some(settings);
        self.error.clear();
        self.notice.clear();
    }

    /// Reverts the draft to the host configuration.
    pub fn discard(&mut self) {
        self.draft = self.reference().clone();
        self.previous_draft = self.draft.clone();
        self.requested = None;
        self.rejected = None;
        self.error.clear();
    }

    /// Optional shortcut for the same validated automatic submission path.
    pub fn request_apply(&mut self) {
        self.apply_requested = true;
    }

    /// Call last in every frame, after the pages edited `draft`.
    #[allow(clippy::too_many_arguments)]
    pub fn end_frame(
        &mut self,
        now: f64,
        pointer_down: bool,
        typing: bool,
        spec: PrepareSpec,
        validator: &mut Validator,
        history: &mut OperationHistory,
        actions: &mut Actions,
    ) {
        let apply_requested = std::mem::take(&mut self.apply_requested);
        if let Some((_, at)) = &self.last_commit
            && now - at > COMMIT_TIMEOUT_SECONDS
        {
            self.last_commit = None;
            self.notice = "The host did not accept the last change; showing host settings.".into();
            self.draft = self.host.clone();
            self.previous_draft = self.host.clone();
        }
        if self.draft != self.previous_draft {
            self.changed_at = now;
            self.previous_draft = self.draft.clone();
            self.notice.clear();
            if self.rejected.as_ref() != Some(&self.draft) {
                self.error.clear();
            }
        }
        match classify(&self.draft, self.reference()) {
            ChangeClass::None => {
                self.requested = None;
                self.rejected = None;
            }
            ChangeClass::Continuous => {
                match ScalarId::Mix
                    .spec()
                    .validate(self.draft.mix, spec.sample_rate())
                {
                    Ok(_) => {
                        self.requested = None;
                        let next = self.draft.clone();
                        self.commit(next, history, now, pointer_down, actions);
                    }
                    Err(e) => self.error = format!("Dry/Wet: {e:?}"),
                }
            }
            ChangeClass::Structural => {
                let settled = !pointer_down && !typing && now - self.changed_at >= SETTLE_SECONDS;
                let already = self
                    .requested
                    .as_ref()
                    .is_some_and(|(_, s)| *s == self.draft);
                let failed = self.rejected.as_ref() == Some(&self.draft);
                if (settled || apply_requested) && !already && (!failed || apply_requested) {
                    self.error.clear();
                    self.rejected = None;
                    self.generation += 1;
                    self.requested = Some((self.generation, self.draft.clone()));
                    validator.request(self.generation, self.draft.clone(), spec);
                }
            }
        }
        history.end_frame(pointer_down);
    }

    pub fn phase(&self, pending: bool) -> Phase {
        if !self.error.is_empty() {
            Phase::Rejected
        } else if self.requested.is_some() {
            Phase::Validating
        } else if self.has_local_edits() {
            Phase::Editing
        } else if self.last_commit.is_some() {
            Phase::Committing
        } else if pending {
            Phase::Queued
        } else {
            Phase::Active
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;
    use reverb_parameters::DelayLines;
    use std::time::{Duration, Instant};

    fn spec() -> PrepareSpec {
        PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap()
    }

    fn actions() -> Actions {
        Actions {
            settings: None,
            freeze: 0,
            measure: false,
            host: Vec::new(),
        }
    }

    struct Rig {
        sync: Sync,
        validator: Validator,
        history: OperationHistory,
        host: Settings,
        now: f64,
    }

    impl Rig {
        fn new() -> Self {
            let host = Settings::default();
            let mut sync = Sync::default();
            sync.observe_host(&host);
            Self {
                sync,
                validator: Validator::default(),
                history: OperationHistory::default(),
                host,
                now: 0.0,
            }
        }
        /// One editor frame; `edit` mutates the draft like a page would.
        fn frame(&mut self, pointer_down: bool, edit: impl FnOnce(&mut Settings)) {
            self.now += 0.05;
            let mut actions = actions();
            self.sync.observe_host(&self.host);
            self.sync.poll(
                &self.validator,
                &mut self.history,
                self.now,
                pointer_down,
                &mut actions,
            );
            edit(&mut self.sync.draft);
            self.sync.end_frame(
                self.now,
                pointer_down,
                false,
                spec(),
                &mut self.validator,
                &mut self.history,
                &mut actions,
            );
            if let Some(next) = actions.settings {
                self.host = next; // The wrapper writes the host state.
            }
        }
        fn settle(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(20);
            while self.sync.phase(false) != Phase::Active
                && self.sync.phase(false) != Phase::Rejected
            {
                assert!(
                    Instant::now() < deadline,
                    "did not settle: {:?}",
                    self.sync.phase(false)
                );
                std::thread::sleep(Duration::from_millis(5));
                self.frame(false, |_| {});
            }
            self.frame(false, |_| {});
        }
    }

    #[test]
    fn classification() {
        let a = Settings::default();
        let mut b = a.clone();
        assert_eq!(classify(&a, &b), ChangeClass::None);
        b.mix = 55.0;
        assert_eq!(classify(&b, &a), ChangeClass::Continuous);
        b.pre_delay_ms = 10.0;
        assert_eq!(classify(&b, &a), ChangeClass::Structural);
    }

    #[test]
    fn mix_drag_commits_continuously_with_one_history_entry() {
        let mut rig = Rig::new();
        let start = rig.host.clone();
        for i in 1..=10 {
            rig.frame(true, |d| d.mix = 30.0 + i as f32);
            assert_eq!(rig.host.mix, 30.0 + i as f32, "committed while dragging");
        }
        rig.frame(false, |_| {});
        let mut actions = actions();
        let previous = rig.history.undo(&rig.host, spec()).unwrap().unwrap();
        assert_eq!(previous, start);
        assert!(!rig.history.can_undo());
        rig.sync.commit_now(previous, None, rig.now, &mut actions);
        assert_eq!(actions.settings.unwrap().mix, 30.0);
    }

    #[test]
    fn structural_edit_waits_for_release_then_validates() {
        let mut rig = Rig::new();
        rig.frame(true, |d| d.network.lines = DelayLines::Four);
        for _ in 0..5 {
            rig.frame(true, |_| {});
        }
        assert_eq!(
            rig.host.network.lines,
            DelayLines::Eight,
            "not applied during drag"
        );
        rig.settle();
        assert_eq!(rig.host.network.lines, DelayLines::Four);
        assert!(rig.history.can_undo());
        assert_eq!(rig.sync.phase(false), Phase::Active);
    }

    #[test]
    fn apply_now_bypasses_settle_but_not_validation() {
        let mut rig = Rig::new();
        rig.sync.request_apply();
        rig.frame(true, |d| d.pre_delay_ms = 25.0);
        assert_eq!(rig.sync.phase(false), Phase::Validating);
        rig.settle();
        assert_eq!(rig.host.pre_delay_ms, 25.0);
        rig.sync.request_apply();
        rig.frame(true, |d| d.decay.seconds = 500.0);
        rig.settle();
        assert_eq!(rig.sync.phase(false), Phase::Rejected);
        assert_eq!(rig.host.pre_delay_ms, 25.0);
        assert_ne!(rig.host.decay.seconds, 500.0);
    }

    #[test]
    fn invalid_edit_keeps_draft_and_host() {
        let mut rig = Rig::new();
        let before = rig.host.clone();
        rig.frame(false, |d| d.decay.seconds = 500.0);
        rig.settle();
        assert_eq!(rig.host, before);
        assert_eq!(rig.sync.phase(false), Phase::Rejected);
        assert_eq!(
            rig.sync.draft.decay.seconds, 500.0,
            "draft kept for correction"
        );
        // Correcting the value clears the error and applies.
        rig.frame(false, |d| d.decay.seconds = 5.0);
        rig.settle();
        assert_eq!(rig.host.decay.seconds, 5.0);
        assert!(rig.sync.error.is_empty());
    }

    #[test]
    fn stale_generation_is_ignored() {
        let mut rig = Rig::new();
        rig.frame(false, |d| d.pre_delay_ms = 10.0);
        for _ in 0..4 {
            rig.frame(false, |_| {}); // request generation 1
        }
        rig.frame(false, |d| d.pre_delay_ms = 20.0);
        rig.settle();
        assert_eq!(rig.host.pre_delay_ms, 20.0);
    }

    #[test]
    fn external_host_change_wins_over_unapplied_edit() {
        let mut rig = Rig::new();
        rig.frame(true, |d| d.pre_delay_ms = 99.0);
        let mut restored = Settings::default();
        restored.decay.seconds = 7.0;
        rig.host = restored.clone();
        rig.frame(true, |_| {});
        assert_eq!(rig.sync.draft, restored);
        assert!(!rig.sync.notice.is_empty());
        rig.frame(false, |_| {});
        rig.settle();
        assert_eq!(rig.host, restored);
    }

    #[test]
    fn own_commit_is_not_reported_as_conflict() {
        let mut rig = Rig::new();
        rig.frame(false, |d| d.mix = 70.0);
        rig.frame(false, |_| {});
        assert!(rig.sync.notice.is_empty());
        assert_eq!(rig.sync.phase(false), Phase::Active);
        assert_eq!(rig.sync.phase(true), Phase::Queued);
    }
}
