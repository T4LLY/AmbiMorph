//! Performance: measured block load and DSP diagnostics.
use crate::editor::actions::Actions;
use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use egui::RichText;

pub(crate) fn draw(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    actions: &mut Actions,
) {
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Audio processing load");
        if ui
            .checkbox(&mut actions.measure, "Measure block processing time")
            .changed()
            && !actions.measure
        {
            model.load.clear();
        }
        if snapshot.measure {
            egui::Grid::new("perf_load").spacing([24.0, 6.0]).show(ui, |ui| {
                for (label, value) in [
                    ("Current", snapshot.load),
                    ("Peak", snapshot.peak),
                    ("Mean (last 128 blocks)", snapshot.mean),
                    ("P99 (last 128 blocks)", snapshot.p99),
                ] {
                    ui.label(label);
                    ui.label(RichText::new(format!("{:.2}%", value * 100.0)).strong());
                    ui.end_row();
                }
                ui.label("Overloads");
                ui.label(RichText::new(snapshot.overloads.to_string()).strong());
                ui.end_row();
            });
            if snapshot.load > 1.0 {
                theme::error(ui, "Overload: the last block took longer than real time");
            }
            ui.add_space(4.0);
            model.load.show(ui, 110.0);
            theme::note(ui, "History sampled by the editor every 100 ms (last 12 s). Approximate snapshot, not a benchmark.");
        } else {
            theme::note(ui, "Measurement is off; no load values are shown.");
        }
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        theme::heading(ui, "DSP state");
        egui::Grid::new("perf_dsp")
            .spacing([24.0, 6.0])
            .show(ui, |ui| {
                ui.label("Active FX instances (current graph)");
                ui.label(snapshot.modules.to_string());
                ui.end_row();
                ui.label("Chain + IR buffer memory");
                ui.label(format!("{:.1} KiB", snapshot.chain_bytes as f64 / 1024.0));
                ui.end_row();
                ui.label("Static compensation");
                ui.label(format!("{:.4}", snapshot.compensation));
                ui.end_row();
                ui.label("Fault protection");
                if snapshot.fault {
                    ui.label(
                        RichText::new("✖ DSP fault: wet feedback protected").color(palette::ERROR),
                    );
                } else {
                    ui.label("● OK");
                }
                ui.end_row();
                ui.label("Graph update");
                ui.label(if snapshot.pending {
                    "◌ Preparing / waiting"
                } else {
                    "● Idle"
                });
                ui.end_row();
                ui.label("Audio transition");
                ui.label(if snapshot.active {
                    crate::widgets::meter::transition_name(snapshot.transition_stage)
                } else {
                    "Inactive"
                });
                ui.end_row();
            });
        theme::note(
            ui,
            "Total graph memory and live per-module profiling are not measured. Use the isolated FX benchmark below.",
        );
        theme::note(
            ui,
            "Quality is manual: overload never reduces the line count or disables effects.",
        );
    });
    ui.add_space(8.0);
    super::diagnostics::fx_benchmark(ui, &mut model.diagnostics, snapshot, model.selection.chain);
}
