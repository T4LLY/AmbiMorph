//! Editor model: owns editor-local state and orchestrates one frame.
pub(crate) mod actions;
pub(crate) mod layout;
pub(crate) mod state;
pub(crate) mod synchronization;

use crate::controllers::graph::Validator;
use crate::controllers::history::OperationHistory;
use crate::controllers::prefs::{PrefsStore, default_config_dir};
use crate::pages;
use crate::theme::{self, palette};
use crate::widgets::load_history::LoadHistory;
use crate::widgets::routing::Route;
use actions::{Actions, HostParam};
use egui::{Key, Modifiers};
use reverb_core::audio::PrepareSpec;
use reverb_presets::Settings;
use state::{Page, Selection};
use std::path::PathBuf;
use std::time::Duration;
use synchronization::Sync;

/// Host and DSP state the wrapper reads each frame.
pub struct Snapshot<'a> {
    pub settings: &'a Settings,
    /// Last configuration acknowledged by the audio/control handoff.
    pub accepted: &'a Settings,
    pub spec: PrepareSpec,
    pub active: bool,
    pub gain: f32,
    pub modulation_depth: f32,
    pub bypass: bool,
    /// The wrapper can forward host parameter gestures.
    pub host_control: bool,
    pub message: &'a str,
    pub load: f32,
    pub peak: f32,
    pub mean: f32,
    pub p99: f32,
    pub overloads: u64,
    pub modules: u32,
    pub chain_bytes: u64,
    pub compensation: f32,
    pub fault: bool,
    pub pending: bool,
    pub hybrid_active: bool,
    pub freeze_request: u32,
    pub freeze_status: u32,
    pub measure: bool,
    pub levels: [f32; 4],
    pub transition_stage: u32,
    pub modulation_values: [Option<f32>; reverb_engine::modulation::MAX_SOURCES],
}

pub struct EditorModel {
    pub(crate) page: Page,
    pub(crate) selection: Selection,
    pub(crate) sync: Sync,
    pub(crate) history: OperationHistory,
    pub(crate) validator: Validator,
    pub(crate) prefs: PrefsStore,
    pub(crate) ir: pages::ir::IrPage,
    pub(crate) presets: pages::presets::PresetPage,
    pub(crate) effects: pages::effects::EffectsPage,
    pub(crate) load: LoadHistory,
    pub(crate) diagnostics: crate::controllers::diagnostics::Diagnostics,
    pub(crate) route_view: Route,
    pub(crate) hybrid: pages::hybrid::Form,
    pub(crate) host_gesture: Option<HostParam>,
    pub(crate) output_gain: f32,
    pub(crate) status: String,
    pub(crate) status_at: f64,
}

impl Default for EditorModel {
    fn default() -> Self {
        Self::with_config_dir(default_config_dir())
    }
}

impl EditorModel {
    /// Uses `dir` for editor preferences and the default preset library.
    pub fn with_config_dir(dir: Option<PathBuf>) -> Self {
        let prefs = PrefsStore::load(dir);
        let mut presets = pages::presets::PresetPage::default();
        presets.library.set_dir(prefs.preset_dir());
        Self {
            page: Page::Main,
            selection: Selection::default(),
            sync: Sync::default(),
            history: OperationHistory::default(),
            validator: Validator::default(),
            prefs,
            ir: pages::ir::IrPage::default(),
            presets,
            effects: pages::effects::EffectsPage::default(),
            load: LoadHistory::default(),
            diagnostics: crate::controllers::diagnostics::Diagnostics::default(),
            route_view: Route::FdnOnly,
            hybrid: pages::hybrid::Form::default(),
            host_gesture: None,
            output_gain: 0.0,
            status: String::new(),
            status_at: 0.0,
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot<'_>) -> Actions {
        let ctx = ui.ctx().clone();
        if theme::ensure(&ctx) {
            ctx.set_zoom_factor(self.prefs.prefs.gui_scale);
        }
        let now = ui.input(|i| i.time);
        let pointer_down = ui.input(|i| i.pointer.any_down());
        let mut actions = Actions {
            settings: None,
            freeze: snapshot.freeze_request,
            measure: snapshot.measure,
            host: Vec::new(),
        };
        self.sync.observe_host(snapshot.settings);
        self.sync.poll(
            &self.validator,
            &mut self.history,
            now,
            pointer_down,
            &mut actions,
        );
        pages::hybrid::observe_draft(self);
        pages::ir::tick(self, now);
        self.diagnostics.poll();
        self.presets.library.poll();
        if snapshot.measure {
            self.load.sample(now, snapshot.load);
        }
        if !self.status.is_empty() && now - self.status_at > 4.0 {
            self.status.clear();
        }
        if !ctx.text_edit_focused() {
            self.shortcuts(ui, snapshot, now, &mut actions);
        }
        let lines = self.sync.draft.network.lines.count();
        let chains = self.sync.draft.chains.definitions.len();
        self.selection.clamp(lines, chains);

        egui::Panel::top("ambimorph_header")
            .frame(
                egui::Frame::new()
                    .fill(palette::BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ui, |ui| {
                layout::header(self, ui, snapshot, now, &mut actions)
            });
        egui::Panel::bottom("ambimorph_status")
            .frame(
                egui::Frame::new()
                    .fill(palette::BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(16, 6)),
            )
            .show(ui, |ui| layout::status_bar(self, ui, snapshot));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(palette::BACKGROUND)
                    .inner_margin(egui::Margin::symmetric(16, 8)),
            )
            .show(ui, |ui| {
                layout::banners(self, ui);
                if self.page == Page::Presets {
                    // The preset browser fills the height itself: its list
                    // scrolls and its actions stay pinned at the bottom.
                    self.page(ui, snapshot, now, &mut actions);
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.page(ui, snapshot, now, &mut actions));
                }
            });

        pages::hybrid::observe_draft(self);
        pages::hybrid::auto_apply(self, snapshot);
        let typing = ctx.text_edit_focused();
        let pointer_down = ui.input(|i| i.pointer.any_down());
        self.sync.end_frame(
            now,
            pointer_down,
            typing,
            snapshot.spec,
            &mut self.validator,
            &mut self.history,
            &mut actions,
        );
        if self.validator.busy()
            || self.ir.busy()
            || self.diagnostics.busy()
            || self.presets.library.busy()
            || self.sync.has_local_edits()
        {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
        actions
    }

    fn page(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot<'_>,
        now: f64,
        actions: &mut Actions,
    ) {
        match self.page {
            Page::Main => pages::main::draw(ui, self, snapshot, actions),
            Page::Network => pages::network::draw(ui, self, snapshot),
            Page::Effects => pages::effects::draw(ui, self, snapshot),
            Page::Modulation => pages::modulation::draw(ui, self, snapshot, actions),
            Page::Convolution => {
                pages::hybrid::draw_header(ui, self, snapshot);
                pages::ir::draw(ui, self, snapshot, now);
                pages::hybrid::draw_settings(ui, self, snapshot);
            }
            Page::Presets => pages::presets::draw(ui, self, snapshot, now, actions),
            Page::Performance => pages::performance::draw(ui, self, snapshot, actions),
            Page::Settings => pages::settings::draw(ui, self, snapshot),
        }
    }

    fn shortcuts(
        &mut self,
        ui: &egui::Ui,
        snapshot: &Snapshot<'_>,
        now: f64,
        actions: &mut Actions,
    ) {
        let (redo, undo) = ui.input_mut(|i| {
            let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                || i.consume_key(Modifiers::COMMAND, Key::Y);
            let undo = i.consume_key(Modifiers::COMMAND, Key::Z);
            (redo, undo)
        });
        if redo {
            self.redo(snapshot, now, actions);
        } else if undo {
            self.undo(snapshot, now, actions);
        }
    }

    pub(crate) fn set_status(&mut self, text: impl Into<String>, now: f64) {
        self.status = text.into();
        self.status_at = now;
    }

    pub(crate) fn undo(&mut self, snapshot: &Snapshot<'_>, now: f64, actions: &mut Actions) {
        let current = self.sync.reference().clone();
        match self.history.undo(&current, snapshot.spec) {
            Ok(Some(previous)) => {
                self.sync.commit_now(previous, None, now, actions);
                self.set_status("Undo", now);
            }
            Ok(None) => {}
            Err(error) => self.sync.error = format!("Undo not possible: {error}"),
        }
    }

    pub(crate) fn redo(&mut self, snapshot: &Snapshot<'_>, now: f64, actions: &mut Actions) {
        let current = self.sync.reference().clone();
        match self.history.redo(&current, snapshot.spec) {
            Ok(Some(next)) => {
                self.sync.commit_now(next, None, now, actions);
                self.set_status("Redo", now);
            }
            Ok(None) => {}
            Err(error) => self.sync.error = format!("Redo not possible: {error}"),
        }
    }

    pub(crate) fn swap_ab(&mut self, snapshot: &Snapshot<'_>, now: f64, actions: &mut Actions) {
        let current = self.sync.reference().clone();
        match self.history.swap_ab(&current, snapshot.spec) {
            Ok(Some(other)) => {
                self.sync.commit_now(other, None, now, actions);
                self.set_status("Swapped A/B", now);
            }
            Ok(None) => self.set_status("Stored the current settings for A/B comparison", now),
            Err(error) => self.sync.error = format!("A/B not possible: {error}"),
        }
    }
}
