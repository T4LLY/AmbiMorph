//! IR editing and acquisition within the unified Convolution page.
mod analysis;
mod generate;
mod library;
mod recipe;
mod state;

use crate::controllers::ir_jobs::describe;
use crate::controllers::wav_picker;
use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use crate::widgets::waveform::{self, View, Waveform};
use crate::widgets::{Field, caption, top_row};
use analysis::Measurement;
use egui::RichText;
use reverb_ir::offline::{ALGORITHM_VERSION, Alignment, EditRecipe, analyze, morph};
use state::{Output, SlotId, start_generation};
use std::sync::Arc;

pub(crate) use state::IrPage;

pub(crate) fn tick(model: &mut EditorModel, now: f64) {
    let page = &mut model.ir;
    if let Some(result) = page.picker.as_mut().and_then(|(_, picker)| picker.poll())
        && let Some((target, _)) = page.picker.take()
    {
        match result {
            Ok(Some(path)) => {
                page.path = path.clone();
                page.load(target, path);
            }
            Ok(None) => {}
            Err(error) => page.slots[target.index()].error = error,
        }
    }
    let loaded = model.ir.poll();
    model.ir.schedule_renders(now);
    for (index, loaded) in loaded.into_iter().enumerate() {
        if loaded {
            super::hybrid::audition_loaded(model, index);
        }
    }
}

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>, now: f64) {
    let draft = model.sync.draft.clone();
    let page = &mut model.ir;
    // Files dropped onto the editor window (when the host forwards them).
    let dropped: Vec<String> = ui.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_string_lossy().into_owned())
            .collect()
    });
    if let Some(path) = dropped.into_iter().find(|p| {
        let lower = p.to_ascii_lowercase();
        lower.ends_with(".wav") || lower.ends_with(".wave")
    }) && page.active != SlotId::Morph
        && page.picker.is_none()
    {
        page.path = path.clone();
        page.load(page.active, path);
    }
    let rate = snapshot.spec.sample_rate().round() as u32;

    theme::card().show(ui, |ui| {
        theme::heading(ui, "Impulse Response");
        ui.horizontal_wrapped(|ui| {
            for id in [SlotId::A, SlotId::B, SlotId::Morph] {
                let slot = &page.slots[id.index()];
                let mark = if slot.job.is_some() {
                    " …"
                } else if slot.original.is_some() {
                    " •"
                } else {
                    ""
                };
                if ui
                    .selectable_label(page.active == id, format!("{}{mark}", id.label()))
                    .clicked()
                {
                    page.active = id;
                    page.view = View::default();
                }
            }
        });
        if let Some((target, _)) = &page.picker {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(format!("Selecting WAV for {}", target.label()));
            });
            if ui.button("Cancel file selection").clicked() {
                page.picker = None;
            }
        }
        if page.active != SlotId::Morph {
            let ready = page.picker.is_none() && page.slots[page.active.index()].job.is_none();
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled(
                    ready,
                    egui::TextEdit::singleline(&mut page.path)
                        .desired_width((ui.available_width() - 240.0).max(100.0))
                        .hint_text("Absolute path to a .wav file"),
                );
                if ui
                    .add_enabled(
                        ready && wav_picker::AVAILABLE,
                        egui::Button::new("Browse..."),
                    )
                    .clicked()
                {
                    match wav_picker::Picker::start() {
                        Ok(picker) => page.picker = Some((page.active, picker)),
                        Err(error) => page.slots[page.active.index()].error = error,
                    }
                }
                if ui
                    .add_enabled(
                        ready && page.picker.is_none(),
                        egui::Button::new(format!("Load & audition {}", page.active.label())),
                    )
                    .clicked()
                {
                    page.load(page.active, page.path.clone());
                }
            });
        }
        if page.active != SlotId::Morph {
            egui::CollapsingHeader::new("IR Library").show(ui, |ui| {
                let ready = page.picker.is_none() && page.slots[page.active.index()].job.is_none();
                if let Some(path) = ui
                    .add_enabled_ui(ready, |ui| page.library.show(ui, &mut model.prefs))
                    .inner
                {
                    page.path = path.clone();
                    page.load(page.active, path);
                }
            });
        }
    });
    ui.add_space(8.0);

    let active = page.active;
    theme::card().show(ui, |ui| {
        let slot = &mut page.slots[active.index()];
        ui.horizontal_wrapped(|ui| {
            theme::heading(ui, active.label());
            if let Some(asset) = &slot.original {
                ui.label(
                    RichText::new(format!(
                        "{} · {} ch · {:.2} s · {} Hz",
                        slot.source,
                        asset.channels().len(),
                        asset.frames() as f64 / f64::from(asset.sample_rate()),
                        asset.sample_rate(),
                    ))
                    .small()
                    .color(palette::TEXT_DIM),
                );
            }
        });
        if let Some(job) = &slot.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("{} — {} work units", job.label, job.progress()));
                if ui.button("Cancel").clicked() {
                    job.cancel();
                }
            });
        }
        theme::error(ui, &slot.error);
        if slot.failed_edits.as_ref() == Some(&slot.edits)
            && ui.button("Retry recipe render").clicked()
        {
            slot.failed_edits = None;
            slot.changed_at = now;
        }
        let Some(original) = slot.original.clone() else {
            return;
        };
        ui.horizontal(|ui| {
            ui.selectable_value(&mut page.show_original, false, "Edited result");
            ui.selectable_value(&mut page.show_original, true, "Original + handles");
            ui.separator();
            if ui.small_button("Zoom in").clicked() {
                page.view.zoom((page.view.start + page.view.end) * 0.5, 0.5);
            }
            if ui.small_button("Zoom out").clicked() {
                page.view.zoom((page.view.start + page.view.end) * 0.5, 2.0);
            }
            if ui.small_button("Fit").clicked() {
                page.view = View::default();
            }
        });
        let frames = original.frames();
        if page.show_original {
            let mut handles = recipe::handles(&slot.edits, frames);
            let wave = Waveform {
                id: original.content_id() ^ 0x0F,
                channels: original.channels(),
                rate: original.sample_rate(),
                color: palette::SECONDARY,
            };
            if waveform::show(
                ui,
                &wave,
                &mut page.cache,
                &mut page.view,
                Some(&mut handles),
                220.0,
            ) {
                recipe::apply_handles(&mut slot.edits, handles, frames);
                slot.changed_at = now;
            }
        } else {
            let shown = slot.result.clone().unwrap_or_else(|| Arc::clone(&original));
            let wave = Waveform {
                id: shown.content_id(),
                channels: shown.channels(),
                rate: shown.sample_rate(),
                color: palette::ACCENT,
            };
            waveform::show(ui, &wave, &mut page.cache, &mut page.view, None, 220.0);
            if slot.needs_render() {
                theme::note(
                    ui,
                    if slot.failed_edits.as_ref() == Some(&slot.edits) {
                        "Recipe not applied; previous preview retained"
                    } else {
                        "Recipe changed — rendering preview…"
                    },
                );
            }
        }
    });
    ui.add_space(8.0);

    if page.slots[active.index()].original.is_some() {
        egui::CollapsingHeader::new("IR edit recipe (Trim / Fade / Reverse / Stretch / Gain)").default_open(true).show(ui, |ui| {
        theme::card().show(ui, |ui| {
            let slot = &mut page.slots[active.index()];
            let rate = slot.original.as_ref().map_or(48_000, |a| a.sample_rate());
            let frames = slot.original.as_ref().map_or(1, |a| a.frames());
            theme::heading(ui, "Non-destructive edit recipe");
            let mut remove = None;
            let mut swap = None;
            let count = slot.edits.len();
            let mut changed = false;
            for (i, edit) in slot.edits.iter_mut().enumerate() {
                ui.push_id(("step", i), |ui| {
                    egui::Frame::new()
                        .fill(palette::CONTROL)
                        .corner_radius(6)
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{}. {}", i + 1, recipe::step_name(edit))).strong());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("×").on_hover_text("Remove step").clicked() {
                                        remove = Some(i);
                                    }
                                    if ui.add_enabled(i + 1 < count, egui::Button::new("Down").small()).clicked() {
                                        swap = Some((i, i + 1));
                                    }
                                    if ui.add_enabled(i > 0, egui::Button::new("Up").small()).clicked() {
                                        swap = Some((i, i - 1));
                                    }
                                });
                            });
                            changed |= recipe::step_editor(ui, edit, rate);
                        });
                });
            }
            if let Some(i) = remove {
                slot.edits.remove(i);
                changed = true;
            } else if let Some((a, b)) = swap {
                slot.edits.swap(a, b);
                changed = true;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Add step:");
                for kind in recipe::STEP_KINDS {
                    if ui.small_button(kind).clicked()
                        && let Some(edit) = recipe::new_step(kind, frames)
                    {
                        slot.edits.push(edit);
                        changed = true;
                    }
                }
            });
            if changed {
                slot.changed_at = now;
            }
            egui::CollapsingHeader::new("Advanced: recipe JSON")
                .id_salt("ir_recipe_json")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Export").clicked()
                            && let Some(original) = &slot.original
                        {
                            let recipe = EditRecipe {
                                version: ALGORITHM_VERSION,
                                original_id: original.content_id(),
                                edits: slot.edits.clone(),
                            };
                            match serde_json::to_string_pretty(&recipe) {
                                Ok(json) => page.json = json,
                                Err(e) => slot.error = e.to_string(),
                            }
                        }
                        if ui.button("Import").clicked()
                            && let Some(original) = &slot.original
                        {
                            match serde_json::from_str::<EditRecipe>(&page.json) {
                                Ok(recipe)
                                    if recipe.version == ALGORITHM_VERSION
                                        && recipe.original_id == original.content_id() =>
                                {
                                    slot.edits = recipe.edits;
                                    slot.changed_at = now;
                                    slot.error.clear();
                                }
                                Ok(_) => slot.error = "Recipe belongs to another original or algorithm version".into(),
                                Err(e) => slot.error = format!("Recipe JSON: {e}"),
                            }
                        }
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut page.json)
                            .code_editor()
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    );
                });
        });
        });
        ui.add_space(8.0);
    }

    egui::CollapsingHeader::new("Advanced: Generate and analyze IR").show(ui, |ui| {
        ui.columns_const(|[left, right]| {
            theme::card().show(left, |ui| {
                theme::heading(ui, "Generate");
                let can_start =
                    page.active != SlotId::Morph && page.slots[page.active.index()].job.is_none();
                if page.generate.show(ui, rate.max(1), can_start) {
                    start_generation(page, &draft, snapshot.spec, rate);
                }
            });
            theme::card().show(right, |ui| {
                theme::heading(ui, "Band decay analysis (estimate)");
                edges_row(ui, &mut page.analysis_edges);
                recipe::analysis_editor(ui, &mut page.analysis);
                let target = page.active;
                let result = page.slots[target.index()].result.clone();
                if ui
                    .add_enabled(
                        result.is_some() && page.slots[target.index()].job.is_none(),
                        egui::Button::new("Analyze shown result"),
                    )
                    .clicked()
                    && let Some(asset) = result
                {
                    let edges = page.analysis_edges.clone();
                    let config = page.analysis;
                    page.start(target, "analysis", move |job| {
                        let bands = analyze(&asset, &edges, config, job).map_err(describe)?;
                        Ok(Output::Analysis(Measurement {
                            asset_id: asset.content_id(),
                            edges,
                            config,
                            bands,
                        }))
                    });
                }
                if let Some(bands) =
                    page.slots[target.index()].analysis_for(&page.analysis_edges, page.analysis)
                {
                    egui::Grid::new("ir_analysis").striped(true).show(ui, |ui| {
                        ui.label("Band");
                        ui.label("Estimated RT60");
                        ui.label("R²");
                        ui.end_row();
                        for (i, band) in bands.iter().enumerate() {
                            ui.label((i + 1).to_string());
                            ui.label(
                                band.rt60_seconds
                                    .map_or_else(|| "unmeasurable".into(), |s| format!("{s:.3} s")),
                            );
                            ui.label(
                                band.r_squared
                                    .map_or_else(|| "—".into(), |r| format!("{r:.3}")),
                            );
                            ui.end_row();
                        }
                    });
                }
            });
        });
    });
    ui.add_space(8.0);
    egui::CollapsingHeader::new("Advanced: offline IR morph").show(ui, |ui| {
        theme::card().show(ui, |ui| {
            theme::heading(ui, "Morph IR A / IR B");
            let form = &mut page.morph;
            top_row(ui, |ui| {
                Field::new("Delay A", &mut form.delay_a, 0..=10_000_000)
                    .unit("frames")
                    .speed(1.0)
                    .show(ui);
                Field::new("Gain A", &mut form.gain_a, 0.0..=4.0)
                    .speed(0.005)
                    .decimals(3)
                    .show(ui);
                ui.vertical(|ui| {
                    caption(ui, "Polarity A");
                    ui.checkbox(&mut form.invert_a, "Invert");
                });
                Field::new("Delay B", &mut form.delay_b, 0..=10_000_000)
                    .unit("frames")
                    .speed(1.0)
                    .show(ui);
                Field::new("Gain B", &mut form.gain_b, 0.0..=4.0)
                    .speed(0.005)
                    .decimals(3)
                    .show(ui);
                ui.vertical(|ui| {
                    caption(ui, "Polarity B");
                    ui.checkbox(&mut form.invert_b, "Invert");
                });
                Field::new("Amount (A › B)", &mut form.amount, 0.0..=1.0)
                    .speed(0.005)
                    .decimals(3)
                    .show(ui);
            });
            let a = page.slots[SlotId::A.index()].result.clone();
            let b = page.slots[SlotId::B.index()].result.clone();
            let ready =
                a.is_some() && b.is_some() && page.slots[SlotId::Morph.index()].job.is_none();
            if ui
                .add_enabled(ready, egui::Button::new("Morph into Morph result"))
                .on_disabled_hover_text("Prepare IR A and IR B first")
                .clicked()
                && let (Some(a), Some(b)) = (a, b)
            {
                let sign = |invert: bool| if invert { -1.0 } else { 1.0 };
                let alignment = Alignment {
                    delay_a: form.delay_a,
                    delay_b: form.delay_b,
                    gain_a: form.gain_a * sign(form.invert_a),
                    gain_b: form.gain_b * sign(form.invert_b),
                };
                let amount = form.amount;
                page.start(SlotId::Morph, "morph", move |job| {
                    let asset = morph(&a, &b, alignment, amount, job).map_err(describe)?;
                    Ok(Output::Source {
                        asset: Arc::new(asset),
                        source: format!("Morph A/B {:.0}%", amount * 100.0),
                    })
                });
                page.active = SlotId::Morph;
            }
        });
    });
    if !page.message.is_empty() {
        theme::note(ui, page.message.clone());
    }
}

fn edges_row(ui: &mut egui::Ui, edges: &mut Vec<f64>) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Band edges");
        for (i, e) in edges.iter_mut().enumerate() {
            ui.push_id(("analysis_edge", i), |ui| {
                ui.add(
                    egui::DragValue::new(e)
                        .range(20.0..=20_000.0)
                        .speed(5.0)
                        .suffix(" Hz"),
                );
            });
        }
        if ui
            .add_enabled(edges.len() < 8, egui::Button::new("+").small())
            .clicked()
        {
            edges.push(edges.last().map_or(1000.0, |e| (e * 2.0).min(20_000.0)));
        }
        if ui
            .add_enabled(!edges.is_empty(), egui::Button::new("−").small())
            .clicked()
        {
            edges.pop();
        }
    });
}
