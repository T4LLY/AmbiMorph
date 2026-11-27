//! Hybrid: defined route schematics and the explicit non-integrated state.
use crate::editor::EditorModel;
use crate::theme::{self, palette};
use crate::widgets::caption;
use crate::widgets::routing::{self, Route};
use egui::RichText;

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel) {
    theme::card().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            theme::heading(ui, "Hybrid routing  /  Future integration");
            ui.label(
                RichText::new(
                    "● Live hybrid routing is not integrated — audio uses Algorithmic / FDN only",
                )
                .color(palette::WARNING),
            );
        });
        caption(
            ui,
            "Show the schematic of a defined route (display only, does not change audio)",
        );
        ui.horizontal_wrapped(|ui| {
            for route in Route::ALL {
                ui.selectable_value(&mut model.route_view, route, route.label());
            }
        });
        ui.add_space(4.0);
        routing::show(ui, model.route_view, 260.0);
        theme::note(ui, model.route_view.structure());
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            for (label, value) in [
                ("FDN gain", "— (not integrated)"),
                ("IR gain", "— (not integrated)"),
                ("Active route", "Algorithmic / FDN only"),
                ("Reported latency (PDC)", "0 samples"),
            ] {
                ui.vertical(|ui| {
                    caption(ui, label);
                    ui.add_enabled(
                        false,
                        egui::Button::new(value).min_size(egui::vec2(170.0, 26.0)),
                    );
                });
            }
        });
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Route status");
        egui::Grid::new("hybrid_routes")
            .striped(true)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Route").strong());
                ui.label(RichText::new("Structure").strong());
                ui.label(RichText::new("Audio").strong());
                ui.label(RichText::new("Freeze").strong());
                ui.end_row();
                for route in Route::ALL {
                    ui.label(route.label());
                    ui.label(route.structure());
                    ui.label(if route == Route::FdnOnly {
                        "● Active"
                    } else {
                        "○ Not integrated"
                    });
                    ui.label(route.freeze());
                    ui.end_row();
                }
            });
        theme::note(
            ui,
            "Routes are exclusive and acyclic. Dry is never fed into each wet path twice and convolution is never placed inside the FDN feedback loop. ER/Tail start time, crossover window, band decay, early-reflection overlap and direct sound will become editable after Phase 8 approval.",
        );
    });
}
