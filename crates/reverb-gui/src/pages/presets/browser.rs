//! Preset list, selection actions, save/export and the JSON text panel.
use super::{Category, SCOPES, Selected, apply, candidate, target_text};
use crate::controllers::file_dialog::{self, Kind};
use crate::controllers::prefs::Field;
use crate::controllers::preset_library::{SaveError, matches, scope_name};
use crate::editor::actions::Actions;
use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use crate::widgets::caption;
use egui::RichText;
use reverb_presets::{AUDITION_NAMES, Preset, Scope};

pub(super) fn browser(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    theme::heading(ui, "Preset Browser");
    ui.add(
        egui::TextEdit::singleline(&mut model.presets.query)
            .hint_text("Search presets…")
            .desired_width(f32::INFINITY),
    );
    ui.add_space(4.0);
    // The actions stay pinned under the list; only the list scrolls. The bottom
    // panel is laid out first so the list gets whatever height remains.
    egui::Panel::bottom("preset_actions")
        .frame(egui::Frame::new().inner_margin(egui::Margin {
            top: 6,
            ..Default::default()
        }))
        .resizable(false)
        .show(ui, |ui| {
            selection_actions(ui, model, snapshot, now, actions)
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::new())
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("preset_list")
                .auto_shrink([false, false])
                .show(ui, |ui| preset_list(ui, model));
        });
}

fn preset_list(ui: &mut egui::Ui, model: &mut EditorModel) {
    let page = &mut model.presets;
    let favorites = &mut model.prefs.prefs.favorites;
    let mut favorite_changed = false;
    // Two columns: the favourite star, then one full-width row button with the
    // name on the left and the scope on the right.
    let row = |selected: bool, name: RichText, scope: RichText, width: f32| {
        egui::Button::selectable(selected, name)
            .right_text(scope)
            .min_size(egui::vec2(width, 0.0))
    };
    egui::Grid::new("preset_list")
        .striped(true)
        .num_columns(2)
        .spacing([8.0, 4.0])
        .min_col_width(24.0)
        .show(ui, |ui| {
            ui.label("");
            // Inset by the button padding so the headings line up with the row text.
            let pad = ui.spacing().button_padding.x;
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.add_space(pad);
                    ui.label(RichText::new("NAME").small().color(palette::TEXT_DIM))
                },
                |ui| {
                    ui.add_space(pad);
                    ui.label(RichText::new("SCOPE").small().color(palette::TEXT_DIM))
                },
            );
            ui.end_row();
            let mut rows = 0;
            if page.category != Category::Candidates {
                for entry in &page.library.entries {
                    let scope = entry.scope();
                    let visible = match page.category {
                        Category::All => true,
                        Category::Scope(s) => scope == Some(s),
                        Category::Favorites => favorites.contains(&entry.name),
                        Category::Candidates => false,
                    } && matches(&entry.name, &page.query);
                    if !visible {
                        continue;
                    }
                    rows += 1;
                    let fav = favorites.contains(&entry.name);
                    if crate::widgets::favorite::toggle(ui, fav).clicked() {
                        if fav {
                            favorites.remove(&entry.name);
                        } else {
                            favorites.insert(entry.name.clone());
                        }
                        favorite_changed = true;
                    }
                    let selected = page.selected == Some(Selected::File(entry.path.clone()));
                    let (name, scope) = match &entry.preset {
                        Ok(_) => (
                            RichText::new(&entry.name),
                            RichText::new(scope.map_or("—", scope_name)).color(palette::TEXT_DIM),
                        ),
                        Err(_) => (
                            RichText::new(&entry.name).color(palette::ERROR),
                            RichText::new("× unusable").color(palette::ERROR),
                        ),
                    };
                    let mut response = ui.add(row(selected, name, scope, ui.available_width()));
                    if let Err(e) = &entry.preset {
                        response = response.on_hover_text(e);
                    }
                    if response.clicked() {
                        page.selected = Some(Selected::File(entry.path.clone()));
                    }
                    ui.end_row();
                }
            }
            if matches!(
                page.category,
                Category::All | Category::Candidates | Category::Scope(Scope::Full)
            ) {
                for (i, name) in AUDITION_NAMES.iter().enumerate() {
                    if !matches(name, &page.query) {
                        continue;
                    }
                    rows += 1;
                    ui.label("");
                    let selected = page.selected == Some(Selected::Candidate(i));
                    let scope = RichText::new("Full · candidate").color(palette::TEXT_DIM);
                    if ui
                        .add(row(
                            selected,
                            RichText::new(*name),
                            scope,
                            ui.available_width(),
                        ))
                        .on_hover_text(
                            "Trial proposal for listening tests; not an approved factory preset",
                        )
                        .clicked()
                    {
                        page.selected = Some(Selected::Candidate(i));
                    }
                    ui.end_row();
                }
            }
            if rows == 0 {
                ui.label("");
                theme::note(ui, "No presets match");
                ui.end_row();
            }
        });
    if favorite_changed {
        model.prefs.save(Field::Favorites);
    }
}

/// Library errors, the selected preset's target preview and actions, saving
/// and the JSON panel: everything pinned below the scrolling list.
fn selection_actions(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    theme::error(ui, &model.presets.library.error.clone());
    theme::error(ui, &model.prefs.error.clone());
    let selected = model.presets.selected.clone();
    let selected_preset: Option<(String, Result<Preset, String>)> = match &selected {
        Some(Selected::File(path)) => model
            .presets
            .library
            .entries
            .iter()
            .find(|e| &e.path == path)
            .map(|e| (e.name.clone(), e.preset.clone())),
        _ => None,
    };
    // What applying the selection replaces; shown on the apply buttons.
    let target = match (&selected, &selected_preset) {
        (Some(Selected::Candidate(_)), _) => {
            Some(target_text(Scope::Full, 0, 0, &model.sync.draft))
        }
        (Some(Selected::File(_)), Some((_, Ok(preset)))) => Some(target_text(
            preset.scope(),
            model.selection.chain,
            model.selection.module,
            &model.sync.draft,
        )),
        (Some(Selected::File(_)), Some((_, Err(e)))) => {
            theme::error(ui, &format!("Cannot be applied: {e}"));
            None
        }
        _ => None,
    };
    let with_target = |hint: &str| match &target {
        Some(target) if hint.is_empty() => target.clone(),
        Some(target) => format!(
            "{target}
{hint}"
        ),
        None => hint.to_owned(),
    };
    let can_apply = matches!(selected, Some(Selected::Candidate(_)))
        || matches!(&selected_preset, Some((_, Ok(_))));
    let mut audition_clicked = false;
    let mut apply_clicked = false;
    let mut delete_clicked = false;
    ui.horizontal_wrapped(|ui| {
        audition_clicked = ui
            .add_enabled(can_apply, egui::Button::new("Audition"))
            .on_hover_text(with_target("Apply temporarily; Keep or Revert afterwards"))
            .clicked();
        let apply = ui.add_enabled(can_apply, egui::Button::new("Apply selected"));
        apply_clicked = if target.is_some() {
            apply.on_hover_text(with_target("")).clicked()
        } else {
            apply.clicked()
        };
        delete_clicked = ui
            .add_enabled(
                matches!(selected, Some(Selected::File(_))),
                egui::Button::new("Delete…"),
            )
            .clicked();
        if ui
            .add_enabled(file_dialog::AVAILABLE, egui::Button::new("Import…"))
            .on_hover_text("Validate a preset file and copy it into the library")
            .clicked()
        {
            match file_dialog::open(Kind::Json) {
                Ok(Some(path)) => match model
                    .presets
                    .library
                    .import(std::path::Path::new(&path), false)
                {
                    Ok(p) => model.presets.message = format!("Imported {}", p.display()),
                    Err(SaveError::Exists(p)) => {
                        model.presets.message = format!(
                            "× A preset named {} already exists; rename the file first",
                            p.display()
                        )
                    }
                    Err(SaveError::Failed(e)) => {
                        model.presets.message = format!("× Import failed: {e}")
                    }
                },
                Ok(None) => {}
                Err(e) => model.presets.message = format!("× {e}"),
            }
        }
        if ui.button("Rescan").clicked() {
            model.presets.library.scan();
        }
    });
    if audition_clicked || apply_clicked {
        match (&selected, selected_preset) {
            (Some(Selected::Candidate(i)), _) => {
                candidate(model, *i, snapshot, now, actions, audition_clicked)
            }
            (_, Some((name, Ok(preset)))) => apply(
                model,
                &name,
                &preset,
                snapshot,
                now,
                actions,
                audition_clicked,
            ),
            _ => {}
        }
    }
    if delete_clicked && let Some(Selected::File(path)) = &selected {
        model.presets.confirm_delete = Some(path.clone());
    }
    if let Some(path) = model.presets.confirm_delete.clone() {
        ui.horizontal_wrapped(|ui| {
            theme::warning(
                ui,
                &format!(
                    "Delete {}?",
                    path.file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
                ),
            );
            if ui.button("Delete").clicked() {
                model.presets.message = match model.presets.library.delete(&path) {
                    Ok(()) => "Deleted".into(),
                    Err(e) => format!("× {e}"),
                };
                model.presets.selected = None;
                model.presets.confirm_delete = None;
            }
            if ui.button("Cancel").clicked() {
                model.presets.confirm_delete = None;
            }
        });
    }
    ui.separator();
    save_panel(ui, model);
    if !model.presets.message.is_empty() {
        let message = model.presets.message.clone();
        if message.starts_with('×') {
            ui.label(RichText::new(message).color(palette::ERROR));
        } else {
            theme::note(ui, message);
        }
    }
    egui::CollapsingHeader::new("Advanced: preset JSON text")
        .id_salt("preset_json")
        .show(ui, |ui| {
            // Bounded so an open JSON editor cannot squeeze the list away.
            egui::ScrollArea::vertical()
                .id_salt("preset_json_scroll")
                .max_height(240.0)
                .show(ui, |ui| json_panel(ui, model, snapshot, now, actions));
        });
}

fn save_panel(ui: &mut egui::Ui, model: &mut EditorModel) {
    caption(ui, "Save the current settings");
    let stores = target_text(
        model.presets.save_scope,
        model.selection.chain,
        model.selection.module,
        &model.sync.draft,
    )
    .replace("Replaces", "Stores");
    let page = &mut model.presets;
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut page.save_name)
                .hint_text("Preset name")
                .desired_width(200.0),
        );
        egui::ComboBox::from_id_salt("save_scope")
            .selected_text(scope_name(page.save_scope))
            .show_ui(ui, |ui| {
                for scope in SCOPES {
                    ui.selectable_value(&mut page.save_scope, scope, scope_name(scope));
                }
            });
        let capture = || {
            Preset::capture(
                &model.sync.draft,
                page.save_scope,
                model.selection.chain,
                model.selection.module,
            )
        };
        if ui.button("Save").on_hover_text(stores).clicked() {
            match capture() {
                Ok(preset) => match page.library.save(&page.save_name, &preset, false) {
                    Ok(path) => page.message = format!("Saved {}", path.display()),
                    Err(SaveError::Exists(_)) => {
                        page.confirm_overwrite = Some((page.save_name.clone(), preset))
                    }
                    Err(SaveError::Failed(e)) => page.message = format!("× Save failed: {e}"),
                },
                Err(e) => page.message = format!("× {e}"),
            }
        }
        if ui
            .add_enabled(file_dialog::AVAILABLE, egui::Button::new("Export…"))
            .on_hover_text("Write the current settings (selected scope) to a file of your choice")
            .clicked()
        {
            match capture().and_then(|p| p.to_json()) {
                Ok(json) => {
                    match file_dialog::save(Kind::Json, &format!("{}.json", page.save_name.trim()))
                    {
                        Ok(Some(path)) => {
                            page.message = match std::fs::write(&path, json) {
                                Ok(()) => format!("Exported {path}"),
                                Err(e) => format!("× Export failed: {e}"),
                            }
                        }
                        Ok(None) => {}
                        Err(e) => page.message = format!("× {e}"),
                    }
                }
                Err(e) => page.message = format!("× {e}"),
            }
        }
    });
    if let Some((name, preset)) = page.confirm_overwrite.clone() {
        ui.horizontal_wrapped(|ui| {
            theme::warning(ui, &format!("A preset named \"{name}\" exists. Overwrite?"));
            if ui.button("Overwrite").clicked() {
                page.message = match page.library.save(&name, &preset, true) {
                    Ok(path) => format!("Saved {}", path.display()),
                    Err(SaveError::Exists(_)) => "× Could not overwrite".into(),
                    Err(SaveError::Failed(e)) => format!("× Save failed: {e}"),
                };
                page.confirm_overwrite = None;
            }
            if ui.button("Cancel").clicked() {
                page.confirm_overwrite = None;
            }
        });
    }
}

fn json_panel(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    ui.horizontal(|ui| {
        if ui.button("Export current to text").clicked() {
            match Preset::capture(
                &model.sync.draft,
                model.presets.save_scope,
                model.selection.chain,
                model.selection.module,
            )
            .and_then(|p| p.to_json())
            {
                Ok(json) => model.presets.json = json,
                Err(e) => model.presets.message = format!("× {e}"),
            }
        }
        if ui.button("Apply text").clicked() {
            match Preset::from_json(&model.presets.json) {
                Ok(preset) => apply(
                    model,
                    "pasted preset",
                    &preset,
                    snapshot,
                    now,
                    actions,
                    false,
                ),
                Err(e) => {
                    model.presets.message = format!("× Not applied: {e}. Current settings kept.")
                }
            }
        }
    });
    ui.add(
        egui::TextEdit::multiline(&mut model.presets.json)
            .code_editor()
            .desired_rows(8)
            .desired_width(f32::INFINITY),
    );
}
