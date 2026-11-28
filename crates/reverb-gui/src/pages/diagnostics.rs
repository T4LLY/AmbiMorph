//! Offline analysis UI. Measurement data is never written to graph settings.
use crate::controllers::diagnostics::{BAND_NAMES, Diagnostics};
use crate::editor::{EditorModel, Snapshot};
use crate::theme;

pub(crate) fn response_controls(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
) {
    let diagnostics = &mut model.diagnostics;
    ui.horizontal_wrapped(|ui| {
        ui.label("Response length");
        for seconds in [3, 10, 30] {
            ui.selectable_value(&mut diagnostics.seconds, seconds, format!("{seconds} s"));
        }
        if ui
            .add_enabled(
                !diagnostics.busy() && !snapshot.pending && &model.sync.draft == snapshot.settings,
                egui::Button::new("Measure wet RT60 (offline)"),
            )
            .clicked()
        {
            diagnostics.start_response(
                snapshot.settings.clone(),
                snapshot.spec,
                snapshot.modulation_depth,
            );
        }
        if let Some(job) = &diagnostics.response_job {
            ui.label(format!("Working: {} units", job.progress()));
            if ui.button("Cancel").clicked() {
                job.cancel();
            }
        }
    });
    if !diagnostics.response_error.is_empty() {
        theme::error(ui, &diagnostics.response_error);
    }
    if let Some(report) = &diagnostics.response {
        if report.seconds == diagnostics.seconds
            && report.matches(&model.sync.draft, snapshot.spec, snapshot.modulation_depth)
        {
            ui.horizontal_wrapped(|ui| {
                for (name, band) in BAND_NAMES.into_iter().zip(&report.bands) {
                    let value = band
                        .rt60_seconds
                        .map_or_else(|| "—".into(), |s| format!("{s:.2} s"));
                    ui.label(format!("{name}: {value}"))
                        .on_hover_text(format!("Regression R²: {:?}", band.r_squared));
                }
            });
            ui.label(format!(
                "Peak {:.3}; energy ratio {:.4}",
                report.peak, report.energy_ratio
            ));
            ui.label(format!(
                "{} s response; final 100 ms energy: {}",
                report.seconds,
                report
                    .tail_ratio
                    .map_or_else(|| "—".into(), |r| format!("{:.4}%", r * 100.0))
            ));
        } else {
            theme::warning(
                ui,
                "Previous measurement is stale: measure again for the current settings.",
            );
        }
    }
    theme::note(
        ui,
        "Offline wet impulse response, 100% wet, unity host gain, Freeze off, modulation fallback rate. Complementary bands; −5 to −25 dB fit, R² ≥ 0.9. Finite response length can bias RT60; this is not a live or certified measurement.",
    );
}

pub(crate) fn fx_benchmark(
    ui: &mut egui::Ui,
    diagnostics: &mut Diagnostics,
    snapshot: &Snapshot<'_>,
    selected_chain: usize,
) {
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Isolated FX cost");
        let count = snapshot.settings.chains.definitions.len();
        ui.horizontal_wrapped(|ui| {
            ui.label(if count == 0 { "No FX chain".into() } else { format!("Selected chain {} (select in Effects)", selected_chain + 1) });
            if ui.add_enabled(selected_chain < count && !diagnostics.busy() && !snapshot.pending,
                egui::Button::new("Benchmark selected chain")).clicked() {
                diagnostics.start_fx(snapshot.settings.clone(), snapshot.spec, selected_chain);
            }
            if let Some(job) = &diagnostics.fx_job {
                ui.label(format!("Working: {} units", job.progress()));
                if ui.button("Cancel benchmark").clicked() { job.cancel(); }
            }
        });
        if !diagnostics.fx_error.is_empty() { theme::error(ui, &diagnostics.fx_error); }
        if let Some(report) = &diagnostics.fx {
            if report.settings.chains != snapshot.settings.chains || report.chain != selected_chain
                || report.spec.sample_rate() != snapshot.spec.sample_rate()
                || report.spec.layout() != snapshot.spec.layout()
                || report.spec.max_block_size() != snapshot.spec.max_block_size() {
                theme::warning(ui, "Previous benchmark (configuration changed)");
            }
            egui::Grid::new("isolated_fx_cost").striped(true).show(ui, |ui| {
                ui.label("Slot / FX"); ui.label("CPU / stereo instance"); ui.label("DSP memory"); ui.end_row();
                for cost in &report.costs {
                    ui.label(format!("{} / {}", cost.slot + 1, super::effects::catalog::info(cost.name).0));
                    ui.label(format!("{:.3}%", cost.load * 100.0));
                    ui.label(format!("{:.1} KiB", cost.memory as f64 / 1024.0));
                    ui.end_row();
                }
            });
        }
        theme::note(ui, "Runs one independent stereo processor per slot (including bypassed slots), 1 s of deterministic input after warmup. Not live CPU attribution; excludes chain mix, routing, feedback replication and shared modulation. Run while the DAW is stopped for less contention.");
    });
}
