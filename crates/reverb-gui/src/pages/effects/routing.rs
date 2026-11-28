use crate::theme::{self, palette};
use crate::widgets::{caption, top_row};
use egui::RichText;
use reverb_presets::Settings;

/// Chain name in its identifying colour (matches the line patch bay).
fn chain_text(assignment: Option<usize>) -> RichText {
    match assignment {
        Some(i) => RichText::new(format!("Chain {}", i + 1)).color(palette::chain(i)),
        None => RichText::new("No FX").color(palette::TEXT_DIM),
    }
}

pub(super) fn draw(ui: &mut egui::Ui, draft: &mut Settings) {
    theme::heading(ui, "Wet FX routing");
    let chains = draft.chains.definitions.len();
    top_row(ui, |ui| {
        let slots = [
            (
                "wet_fx_pre",
                "Pre",
                "input to reverb",
                &mut draft.chains.pre,
            ),
            (
                "wet_fx_post",
                "Post",
                "reverb output",
                &mut draft.chains.post,
            ),
            (
                "wet_fx_parallel",
                "Parallel",
                "input texture return",
                &mut draft.chains.parallel,
            ),
        ];
        for (i, (id, name, role, assignment)) in slots.into_iter().enumerate() {
            if i > 0 {
                ui.add_space(12.0);
            }
            ui.vertical(|ui| {
                caption(ui, &format!("{name} · {role}"));
                egui::ComboBox::from_id_salt(id)
                    .width(150.0)
                    .selected_text(chain_text(*assignment))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(assignment, None, chain_text(None));
                        for c in 0..chains {
                            ui.selectable_value(assignment, Some(c), chain_text(Some(c)));
                        }
                    });
            });
        }
    });
    theme::note(
        ui,
        "Parallel adds its processed input to the wet output. Chain Mix is return level; start low. All routes share the existing chain library.",
    );
}
