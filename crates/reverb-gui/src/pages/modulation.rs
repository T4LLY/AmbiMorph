//! Modulation: shared routing is not implemented; nothing here is operable.
use crate::editor::EditorModel;
use crate::editor::state::Page;
use crate::theme::{self, palette};
use egui::RichText;

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel) {
    theme::card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme::heading(ui, "Modulation matrix");
            ui.label(
                RichText::new("● Not available — shared target routing and host sync are not implemented")
                    .color(palette::WARNING),
            );
        });
        ui.add_enabled_ui(false, |ui| {
            egui::Grid::new("modulation_matrix")
                .spacing([24.0, 6.0])
                .show(ui, |ui| {
                    for title in ["Source", "Destination", "Amount", "Bypass"] {
                        ui.label(RichText::new(title).strong());
                    }
                    ui.end_row();
                    for _ in 0..2 {
                        for _ in 0..4 {
                            ui.label("—");
                        }
                        ui.end_row();
                    }
                });
        });
        theme::note(
            ui,
            "Targets, units, depth limits and stability rules must be decided before the matrix is enabled. No inactive routing is presented as working.",
        );
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Module-local modulation (available)");
        theme::note(
            ui,
            "Phaser, Delay Modulation, Frequency Shift and Ring Modulation carry their own rate/depth parameters inside FX chains.",
        );
        if ui.button("Open Effects").clicked() {
            model.page = Page::Effects;
        }
    });
}
