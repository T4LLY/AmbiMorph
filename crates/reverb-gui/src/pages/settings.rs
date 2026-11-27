//! Settings: GUI scale, policies, IR limits, host info, preset folder.
use crate::controllers::prefs::{SCALE_RANGE, sanitize_scale};
use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use crate::widgets::caption;
use egui::RichText;
use reverb_core::audio::BusLayout;
use std::path::PathBuf;

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Editor");
        let mut scale = model.prefs.prefs.gui_scale;
        ui.horizontal(|ui| {
            ui.label("GUI scale");
            let response = ui.add(
                egui::Slider::new(&mut scale, SCALE_RANGE)
                    .step_by(0.05)
                    .suffix("×"),
            );
            if response.drag_stopped() || (response.changed() && !response.dragged()) {
                model.prefs.prefs.gui_scale = sanitize_scale(scale);
                ui.ctx().set_zoom_factor(model.prefs.prefs.gui_scale);
                model.prefs.save();
            } else if response.dragged() {
                model.prefs.prefs.gui_scale = scale;
            }
        });
        theme::note(
            ui,
            "Stored in the editor preferences and restored when the editor opens.",
        );
        theme::error(ui, &model.prefs.error.clone());
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Host");
        egui::Grid::new("settings_host").spacing([24.0, 6.0]).show(ui, |ui| {
            ui.label("Sample rate");
            ui.label(format!(
                "{:.0} Hz{}",
                snapshot.spec.sample_rate(),
                if snapshot.active { "" } else { " (inactive: 48 kHz preview validation)" }
            ));
            ui.end_row();
            ui.label("Max block size");
            ui.label(format!("{} samples", snapshot.spec.max_block_size()));
            ui.end_row();
            ui.label("Bus");
            ui.label(match snapshot.spec.layout() {
                BusLayout::MonoToStereo => "Mono → Stereo",
                BusLayout::StereoToStereo => "Stereo → Stereo",
            });
            ui.end_row();
            ui.label("Reported latency");
            ui.label("0 samples (wet delays and pre-delay are intentional)");
            ui.end_row();
            ui.label("Host parameters");
            ui.label("Output gain and bypass (automatable); graph settings are saved in the DAW state");
            ui.end_row();
        });
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Quality and resources");
        theme::note(ui, "Quality is manual. Overload never reduces the line count or disables effects automatically.");
        caption(ui, "IR preview resource limits (shared with the IR page)");
        model.ir.limits.show(ui);
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Preset library");
        let current = model
            .presets
            .library
            .dir
            .as_ref()
            .map_or_else(|| "(none)".into(), |d| d.display().to_string());
        ui.label(RichText::new(current).color(palette::TEXT_DIM));
        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 180.0).max(160.0), 24.0],
                egui::TextEdit::singleline(&mut model.presets.folder_input)
                    .hint_text("Preset folder path"),
            );
            if ui.button("Use folder").clicked() {
                let path = PathBuf::from(model.presets.folder_input.trim());
                if path.as_os_str().is_empty() {
                    model.prefs.prefs.preset_dir = None;
                } else {
                    model.prefs.prefs.preset_dir = Some(path);
                }
                model.prefs.save();
                model.presets.library.set_dir(model.prefs.preset_dir());
            }
            if ui.button("Default").clicked() {
                model.prefs.prefs.preset_dir = None;
                model.presets.folder_input.clear();
                model.prefs.save();
                model.presets.library.set_dir(model.prefs.preset_dir());
            }
        });
        theme::note(
            ui,
            "Presets are plain AmbiMorph preset JSON files; the name is the file name.",
        );
    });
    ui.add_space(8.0);
    egui::CollapsingHeader::new("Developer details")
        .id_salt("settings_dev")
        .show(ui, |ui| {
            ui.label(format!("Host message: {}", snapshot.message));
            ui.label(format!("Graph pending: {}", snapshot.pending));
            ui.label(format!(
                "Freeze request/status: {}/{}",
                snapshot.freeze_request, snapshot.freeze_status
            ));
            ui.label(format!(
                "Editor config folder: {}",
                model
                    .prefs
                    .config_dir()
                    .map_or_else(|| "(none)".into(), |d| d.display().to_string())
            ));
        });
}
