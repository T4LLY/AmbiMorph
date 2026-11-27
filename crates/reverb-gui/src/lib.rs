//! Host-independent egui editor for control-side settings.
mod effects;
mod ir_preview;
mod main_page;
mod network;
mod presets;
mod wav_picker;

use reverb_core::audio::PrepareSpec;
use reverb_presets::{History, Scope, Settings};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Main,
    Network,
    Effects,
    Modulation,
    Performance,
    Presets,
    Settings,
}

pub struct Snapshot<'a> {
    pub settings: &'a Settings,
    pub spec: PrepareSpec,
    pub active: bool,
    pub gain: f32,
    pub bypass: bool,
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
    pub freeze_request: u32,
    pub freeze_status: u32,
    pub measure: bool,
}

pub struct Actions {
    pub settings: Option<Settings>,
    pub freeze: u32,
    pub measure: bool,
}

#[derive(Default)]
pub struct EditorModel {
    page: Page,
    draft: Settings,
    baseline: Settings,
    initialized: bool,
    conflict: bool,
    history: History,
    chain: usize,
    module: usize,
    scope: Scope,
    json: String,
    error: String,
    ir_preview: ir_preview::IrPreview,
}
impl EditorModel {
    pub fn draw(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot<'_>) -> Actions {
        if !self.initialized || &self.baseline != snapshot.settings {
            if !self.initialized || self.draft == self.baseline {
                self.draft = snapshot.settings.clone();
                self.conflict = false;
            } else if self.draft != *snapshot.settings {
                self.conflict = true;
                self.error = "Host settings changed; discard the draft before applying.".into();
            }
            self.baseline = snapshot.settings.clone();
            self.initialized = true;
        }
        let mut actions = Actions {
            settings: None,
            freeze: snapshot.freeze_request,
            measure: snapshot.measure,
        };
        ui.heading(concat!("AmbiMorph  ", env!("CARGO_PKG_VERSION")));
        ui.horizontal_wrapped(|ui| {
            for (page, label) in [
                (Page::Main, "Main"),
                (Page::Network, "Network"),
                (Page::Effects, "Effects"),
                (Page::Modulation, "Modulation"),
                (Page::Performance, "Performance"),
                (Page::Presets, "Presets"),
                (Page::Settings, "Settings"),
            ] {
                ui.selectable_value(&mut self.page, page, label);
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.draft != *snapshot.settings && !self.conflict && !snapshot.pending,
                    egui::Button::new("Apply settings"),
                )
                .clicked()
            {
                match self.draft.prepare(snapshot.spec) {
                    Ok(_) => {
                        self.history.record(snapshot.settings.clone());
                        actions.settings = Some(self.draft.clone());
                        self.error.clear();
                    }
                    Err(error) => self.error = error,
                }
            }
            if ui.button("Discard draft").clicked() {
                self.draft = snapshot.settings.clone();
                self.error.clear();
                self.conflict = false;
            }
            if self.draft != *snapshot.settings {
                ui.label("Unapplied edits");
            }
            if snapshot.pending {
                ui.label("Graph queued (may be waiting for a transition)");
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(egui::Color32::LIGHT_RED, &self.error);
        }
        ui.label(snapshot.message);
        if !snapshot.active {
            ui.label(
                "Inactive: preview validation at 48 kHz; actual rate is checked at activation.",
            );
        }
        egui::ScrollArea::vertical().show(ui, |ui| match self.page {
            Page::Main => main_page::draw(ui, &mut self.draft, snapshot, &mut actions.freeze),
            Page::Network => network::draw(ui, &mut self.draft, snapshot.spec.sample_rate(), &mut self.error),
            Page::Effects => effects::draw(ui, &mut self.draft, &mut self.chain, &mut self.module),
            Page::Modulation => {
                ui.heading("Modulation");
                ui.label("Source primitives exist; shared target routing and host sync are not ready. No inactive routing controls are presented as working.");
                ui.label("Module-local modulation parameters are available in Effects.");
            }
            Page::Performance => {
                ui.heading("Audio processing");
                ui.checkbox(&mut actions.measure, "Measure block processing time");
                if snapshot.measure {
                    ui.label(format!("Current {:.2}% / peak {:.2}%", snapshot.load * 100.0, snapshot.peak * 100.0));
                    ui.label(format!("Mean {:.2}% / P99 {:.2}% (last 128 measured blocks) / overloads {}", snapshot.mean * 100.0, snapshot.p99 * 100.0, snapshot.overloads));
                }
                ui.label(format!("Active FX: {} | chain memory: {} bytes", snapshot.modules, snapshot.chain_bytes));
                ui.label(format!("Static compensation: {:.4}", snapshot.compensation));
                if snapshot.fault { ui.colored_label(egui::Color32::LIGHT_RED, "DSP fault: wet feedback protected"); }
                if snapshot.load > 1.0 && snapshot.measure { ui.colored_label(egui::Color32::LIGHT_RED, "Overload"); }
                ui.label("Total graph memory and detailed module profiling are not connected yet.");
            }
            Page::Presets => presets::draw(ui, self, snapshot, &mut actions),
            Page::Settings => {
                ui.heading("Host settings");
                ui.label(format!("Sample rate: {:.0} Hz", snapshot.spec.sample_rate()));
                ui.label("Quality is manual. Overload never reduces line count or disables effects.");
                ui.label("VST3 output gain and bypass use host parameters. Reported latency: 0 samples; wet delays are intentional.");
                ui.separator();
                self.ir_preview.draw(ui);
            }
        });
        actions
    }
}
