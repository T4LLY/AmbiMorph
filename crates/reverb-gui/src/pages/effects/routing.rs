use crate::theme;
use reverb_presets::Settings;

pub(super) fn draw(ui: &mut egui::Ui, draft: &mut Settings) {
    theme::heading(ui, "Wet FX routing");
    let chains = draft.chains.definitions.len();
    for (name, assignment) in [
        ("Pre (input to reverb)", &mut draft.chains.pre),
        ("Post (reverb output)", &mut draft.chains.post),
        (
            "Parallel (input texture return)",
            &mut draft.chains.parallel,
        ),
    ] {
        ui.horizontal(|ui| {
            ui.label(name);
            egui::ComboBox::from_id_salt(name)
                .selected_text(
                    assignment.map_or_else(|| "No FX".to_string(), |i| format!("Chain {}", i + 1)),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(assignment, None, "No FX");
                    for i in 0..chains {
                        ui.selectable_value(assignment, Some(i), format!("Chain {}", i + 1));
                    }
                });
        });
    }
    theme::note(
        ui,
        "Parallel adds its processed input to the wet output. Chain Mix is return level; start low. All routes share the existing chain library.",
    );
}
