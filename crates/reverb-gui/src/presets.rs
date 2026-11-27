use crate::{Actions, EditorModel, Snapshot};
use reverb_presets::{AUDITION_NAMES, Preset, Scope, audition};

pub(crate) fn draw(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    actions: &mut Actions,
) {
    let spec = snapshot.spec;
    ui.label("JSON presets are editable text for copy/paste. Full graph excludes host-owned gain and bypass. Apply to commit the loaded draft.");
    ui.horizontal_wrapped(|ui| {
        let ready = model.draft == *snapshot.settings
            && !snapshot.pending
            && !model.conflict
            && actions.settings.is_none();
        let result = if ui.add_enabled(ready, egui::Button::new("Undo")).clicked() {
            model.history.undo(snapshot.settings, spec)
        } else if ui.add_enabled(ready, egui::Button::new("Redo")).clicked() {
            model.history.redo(snapshot.settings, spec)
        } else if ui
            .add_enabled(ready, egui::Button::new("Swap A/B"))
            .clicked()
        {
            model.history.swap_ab(snapshot.settings, spec)
        } else {
            Ok(None)
        };
        match result {
            Ok(Some(next)) => {
                model.draft = next.clone();
                actions.settings = Some(next);
                model.error.clear();
            }
            Ok(None) => {}
            Err(e) => model.error = e,
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (scope, name) in [
            (Scope::Full, "Full graph"),
            (Scope::Network, "Network"),
            (Scope::Chain, "FX Chain"),
            (Scope::Module, "Module"),
            (Scope::Decay, "Decay"),
            (Scope::Spatial, "Spatial"),
        ] {
            ui.selectable_value(&mut model.scope, scope, name);
        }
    });
    ui.label("Modulation presets await shared modulation routing. FX partial loads target the selected chain/module in Effects.");
    ui.horizontal(|ui| {
        if ui.button("Export draft JSON").clicked() {
            match model
                .draft
                .prepare(spec)
                .and_then(|_| Preset::capture(&model.draft, model.scope, model.chain, model.module))
                .and_then(|p| p.to_json())
            {
                Ok(json) => {
                    model.json = json;
                    model.error.clear();
                }
                Err(e) => model.error = e,
            }
        }
        if ui.button("Import JSON into draft").clicked() {
            match Preset::from_json(&model.json)
                .and_then(|p| p.apply(&model.draft, model.chain, model.module, spec))
            {
                Ok(next) => {
                    model.draft = next;
                    model.error.clear();
                }
                Err(e) => model.error = e,
            }
        }
    });
    ui.add(
        egui::TextEdit::multiline(&mut model.json)
            .desired_rows(9)
            .desired_width(f32::INFINITY)
            .code_editor(),
    );
    ui.separator();
    ui.heading("Audition preset candidates (not final)");
    ui.label("Proposed values for listening tests only; not level-matched or approved as factory settings.");
    ui.horizontal_wrapped(|ui| {
        for (i, name) in AUDITION_NAMES.iter().enumerate() {
            if ui.button(*name).clicked()
                && let Some(next) = audition(i)
            {
                model.draft = next;
            }
        }
    });
}
