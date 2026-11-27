use reverb_core::delay::Distribution;
use reverb_parameters::{DelayLines, DiffusionEngine};
use reverb_presets::Settings;

pub(crate) fn draw(ui: &mut egui::Ui, settings: &mut Settings, rate: f32, error: &mut String) {
    let network = &mut settings.network;
    let mut requested_lines = network.lines;
    ui.horizontal(|ui| {
        for n in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
            ui.selectable_value(&mut requested_lines, n, format!("{} lines", n.count()));
        }
    });
    if requested_lines != network.lines {
        match network.resolved_plan(rate) {
            Ok(plan) => {
                network.delays = plan;
                network.lines = requested_lines;
                error.clear();
            }
            Err(e) => *error = e,
        }
    }
    ui.horizontal(|ui| {
        ui.selectable_value(&mut network.engine, DiffusionEngine::Matrix, "Matrix");
        ui.selectable_value(&mut network.engine, DiffusionEngine::AllPass, "All-pass");
        ui.selectable_value(
            &mut network.engine,
            DiffusionEngine::Scattering,
            "Scattering",
        );
    });
    ui.add(egui::DragValue::new(&mut network.delays.seed).prefix("Seed "));
    ui.add(egui::Slider::new(&mut network.delays.size, 0.1..=10.0).text("Size"));
    ui.add(
        egui::Slider::new(&mut network.delays.center_ms, 1.0..=1000.0)
            .logarithmic(true)
            .text("Center ms"),
    );
    ui.add(egui::Slider::new(&mut network.delays.spread, 0.0..=1.0).text("Spread"));
    ui.add(egui::Slider::new(&mut network.delays.regularity, 0.0..=1.0).text("Regularity"));
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut network.delays.distribution,
            Distribution::Linear,
            "Linear",
        );
        ui.selectable_value(
            &mut network.delays.distribution,
            Distribution::Logarithmic,
            "Logarithmic",
        );
        if ui.button("Regenerate unlocked").clicked() {
            match network.regenerate(rate) {
                Ok(()) => error.clear(),
                Err(e) => *error = e,
            }
        }
    });
    let resolved = network.resolved_plan(rate).ok();
    ui.label(
        "Inactive line settings are retained. Values are ms; the actual sample count is rounded.",
    );
    for i in 0..network.lines.count() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Line {}", i + 1));
                let mut value = resolved
                    .as_ref()
                    .and_then(|p| p.manual_ms[i])
                    .unwrap_or(37.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut value)
                            .range(1.0..=1000.0)
                            .speed(0.1),
                    )
                    .changed()
                {
                    network.delays.manual_ms[i] = Some(value);
                }
                if ui.checkbox(&mut network.delays.locked[i], "Lock").changed()
                    && network.delays.locked[i]
                {
                    network.delays.manual_ms[i] = Some(value);
                }
                if ui.button("Auto").clicked() {
                    network.delays.manual_ms[i] = None;
                    network.delays.locked[i] = false;
                }
                for (ch, label) in ["In L", "In R"].into_iter().enumerate() {
                    ui.add(
                        egui::DragValue::new(&mut settings.spatial.input[i][ch])
                            .range(-1.0..=1.0)
                            .speed(0.01)
                            .prefix(label),
                    );
                }
                for (ch, label) in ["Out L", "Out R"].into_iter().enumerate() {
                    ui.add(
                        egui::DragValue::new(&mut settings.spatial.output[i][ch])
                            .range(-1.0..=1.0)
                            .speed(0.01)
                            .prefix(label),
                    );
                }
            });
        });
    }
}
