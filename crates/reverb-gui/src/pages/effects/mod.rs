//! Effects: chain list, module cards with drag-and-drop ordering, a
//! type-specific module panel and the line × chain assignment table.
pub(crate) mod catalog;
mod macro_shape;
mod macros;
mod parameters;
mod routing;
mod texture_parameters;

use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use crate::widgets::{Knob, Scale, caption};
use egui::{RichText, Sense};
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_parameters::{MAX_CHAINS, MAX_MODULES_PER_CHAIN};
use reverb_presets::Settings;

#[derive(Default)]
pub(crate) struct EffectsPage {
    search: String,
}

/// Payload for module drag-and-drop within the selected chain.
#[derive(Clone, Copy)]
struct Dragged(usize);

pub(crate) fn assigned_lines(settings: &Settings, chain: usize) -> Vec<usize> {
    (0..settings.network.lines.count())
        .filter(|&l| settings.chains.lines[l] == Some(chain))
        .collect()
}

/// Removes a chain and remaps line assignments that pointed after it.
pub(crate) fn delete_chain(settings: &mut Settings, chain: usize) {
    if chain >= settings.chains.definitions.len() {
        return;
    }
    settings.chains.definitions.remove(chain);
    for assignment in settings.chains.lines.iter_mut().chain([
        &mut settings.chains.pre,
        &mut settings.chains.post,
        &mut settings.chains.parallel,
    ]) {
        *assignment = assignment.and_then(|i| match i.cmp(&chain) {
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(i - 1),
            std::cmp::Ordering::Less => Some(i),
        });
    }
}

/// Moves module `from` so that it ends at index `to` (indices before removal).
pub(crate) fn move_module(modules: &mut Vec<EffectSlot>, from: usize, to: usize) -> usize {
    if from >= modules.len() {
        return from;
    }
    let item = modules.remove(from);
    let target = if to > from { to - 1 } else { to }.min(modules.len());
    modules.insert(target, item);
    target
}

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    let rate = snapshot.spec.sample_rate();
    let draft = &mut model.sync.draft;
    let selection = &mut model.selection;
    let page = &mut model.effects;
    theme::card().show(ui, |ui| routing::draw(ui, draft));
    ui.columns_const(|[left, right]| {
        theme::card().show(left, |ui| {
            chains_panel(ui, draft, &mut selection.chain, &mut selection.module, page)
        });
        theme::card().show(right, |ui| {
            module_panel(ui, draft, selection.chain, &mut selection.module, rate)
        });
    });
    ui.add_space(8.0);
    if let Some(chain) = draft.chains.definitions.get_mut(selection.chain) {
        theme::card().show(ui, |ui| macros::draw(ui, chain));
    }
    theme::card().show(ui, |ui| assignment_table(ui, draft));
}

fn chains_panel(
    ui: &mut egui::Ui,
    draft: &mut Settings,
    chain: &mut usize,
    module: &mut usize,
    page: &mut EffectsPage,
) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..draft.chains.definitions.len() {
            if ui
                .selectable_label(*chain == i, format!("Chain {}", i + 1))
                .clicked()
            {
                *chain = i;
                *module = 0;
            }
        }
        let full = draft.chains.definitions.len() >= MAX_CHAINS;
        if ui
            .add_enabled(!full, egui::Button::new("+ Chain"))
            .on_disabled_hover_text(format!("At most {MAX_CHAINS} chains"))
            .clicked()
        {
            draft.chains.definitions.push(ChainDefinition {
                modules: Vec::new(),
                mix: 1.0,
                bypass: false,
            });
            *chain = draft.chains.definitions.len() - 1;
            *module = 0;
        }
    });
    if draft.chains.definitions.is_empty() {
        theme::note(
            ui,
            "No FX chains. Add a chain, then assign it to lines in Network or below.",
        );
        return;
    }
    *chain = (*chain).min(draft.chains.definitions.len() - 1);
    let lines = assigned_lines(draft, *chain);
    theme::heading(ui, &format!("FX Chain {}", *chain + 1));
    let mut routes: Vec<String> = lines.iter().map(|l| format!("D{}", l + 1)).collect();
    for (name, assigned) in [
        ("Pre", draft.chains.pre),
        ("Post", draft.chains.post),
        ("Parallel", draft.chains.parallel),
    ] {
        if assigned == Some(*chain) {
            routes.push(name.into());
        }
    }
    if routes.is_empty() {
        theme::warning(
            ui,
            "Unassigned chain: changes cannot affect the sound. Assign it in Wet FX routing above or Line assignments below.",
        );
    } else {
        ui.label(
            RichText::new(format!("Assigned: {}", routes.join(", "))).color(palette::TEXT_DIM),
        );
    }
    let full = draft.chains.definitions.len() >= MAX_CHAINS;
    let mut delete = false;
    let mut duplicate = false;
    ui.horizontal_wrapped(|ui| {
        let definition = &mut draft.chains.definitions[*chain];
        Knob::new("Chain mix", &mut definition.mix, Scale::linear(0.0, 1.0))
            .unit("%")
            .display_factor(100.0)
            .decimals(0)
            .default_value(Some(1.0))
            .show(ui);
        ui.vertical(|ui| {
            caption(ui, "Chain");
            ui.checkbox(&mut definition.bypass, "Bypass chain");
            ui.horizontal(|ui| {
                duplicate = ui
                    .add_enabled(!full, egui::Button::new("Duplicate"))
                    .clicked();
                delete = ui
                    .button("Delete")
                    .on_hover_text("Lines using this chain become No FX")
                    .clicked();
            });
        });
    });
    if duplicate {
        let copy = draft.chains.definitions[*chain].clone();
        draft.chains.definitions.push(copy);
        *chain = draft.chains.definitions.len() - 1;
        return;
    }
    if delete {
        delete_chain(draft, *chain);
        *chain = chain.saturating_sub(1);
        *module = 0;
        return;
    }
    ui.add_space(4.0);
    let feedback_assigned = draft.chains.lines.contains(&Some(*chain));
    let modules = &mut draft.chains.definitions[*chain].modules;
    let mut drop_move = None;
    let mut remove = None;
    for (i, slot) in modules.iter_mut().enumerate() {
        let (zone, payload) = ui.dnd_drop_zone::<Dragged, ()>(egui::Frame::new(), |ui| {
            let selected = *module == i;
            let frame = egui::Frame::new()
                .fill(if selected {
                    palette::ACCENT_DARK
                } else {
                    palette::CONTROL
                })
                .corner_radius(6)
                .inner_margin(egui::Margin::symmetric(8, 6));
            frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.dnd_drag_source(ui.scope_id().with(("fx_drag", i)), Dragged(i), |ui| {
                        ui.label(RichText::new("≡").size(18.0).color(palette::TEXT_DIM))
                            .on_hover_text("Drag to reorder");
                    });
                    let title = ui
                        .add(
                            egui::Label::new(RichText::new(catalog::name(&slot.effect)).strong())
                                .sense(Sense::click()),
                        )
                        .on_hover_text("Select");
                    if title.clicked() {
                        *module = i;
                    }
                    ui.label(
                        RichText::new(catalog::category(&slot.effect).label())
                            .small()
                            .color(palette::TEXT_DIM),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button("✖")
                            .on_hover_text("Remove module")
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        let on = !slot.bypass;
                        if ui
                            .selectable_label(on, if on { "ON" } else { "OFF" })
                            .on_hover_text("Module bypass")
                            .clicked()
                        {
                            slot.bypass = on;
                        }
                        ui.label(
                            RichText::new(format!("mix {:.0}%", slot.mix * 100.0))
                                .small()
                                .color(palette::TEXT_DIM),
                        );
                    });
                });
            });
        });
        if zone.response.clicked() {
            *module = i;
        }
        if let Some(dragged) = payload {
            drop_move = Some((dragged.0, i));
        }
    }
    if let Some(i) = remove {
        modules.remove(i);
        *module = (*module).min(modules.len().saturating_sub(1));
    } else if let Some((from, to)) = drop_move
        && from != to
    {
        // Dropping onto a card places the module at that card's position.
        let to = if to > from { to + 1 } else { to };
        *module = move_module(modules, from, to);
    }
    ui.add_space(4.0);
    let full = modules.len() >= MAX_MODULES_PER_CHAIN;
    ui.add_enabled_ui(!full, |ui| {
        ui.menu_button("+ Add Effect", |ui| {
            ui.add(egui::TextEdit::singleline(&mut page.search).hint_text("Search effects…"));
            let results = catalog::search(&page.search);
            if results.is_empty() {
                theme::note(ui, "No matching effect");
            }
            for category in catalog::Category::ALL {
                let items: Vec<_> = results.iter().filter(|r| r.2 == category).collect();
                if items.is_empty() {
                    continue;
                }
                ui.label(
                    RichText::new(category.label())
                        .small()
                        .color(palette::TEXT_DIM),
                );
                for (id, name, _) in items {
                    let Some(effect) = catalog::insertion(id) else {
                        continue;
                    };
                    let external = effect.external_only();
                    let label = if external {
                        format!("{name} · Wet FX")
                    } else {
                        name.to_string()
                    };
                    if ui
                        .add_enabled(!external || !feedback_assigned, egui::Button::new(label))
                        .on_disabled_hover_text("Unassign this chain from feedback lines first")
                        .clicked()
                    {
                        modules.push(EffectSlot {
                            effect,
                            mix: 1.0,
                            bypass: false,
                        });
                        *module = modules.len() - 1;
                        ui.close();
                    }
                }
            }
        });
    });
    if full {
        theme::note(
            ui,
            format!("At most {MAX_MODULES_PER_CHAIN} modules per chain"),
        );
    }
    theme::note(
        ui,
        "Texture / high-cost FX: assign to Pre, Post or Parallel below. Experimental; not certified for Feedback.",
    );
}

fn module_panel(
    ui: &mut egui::Ui,
    draft: &mut Settings,
    chain: usize,
    module: &mut usize,
    rate: f32,
) {
    let Some(definition) = draft.chains.definitions.get_mut(chain) else {
        theme::heading(ui, "Module");
        theme::note(ui, "Select or add a chain.");
        return;
    };
    if definition.modules.is_empty() {
        theme::heading(ui, "Module");
        theme::note(ui, "This chain has no modules. Use + Add Effect.");
        return;
    }
    *module = (*module).min(definition.modules.len() - 1);
    let full = definition.modules.len() >= MAX_MODULES_PER_CHAIN;
    let mut duplicate = false;
    {
        let slot = &mut definition.modules[*module];
        theme::heading(ui, catalog::name(&slot.effect));
        ui.label(
            RichText::new(format!(
                "{} · module {} of chain {}",
                catalog::category(&slot.effect).label(),
                *module + 1,
                chain + 1
            ))
            .color(palette::TEXT_DIM),
        );
        ui.add_space(6.0);
        parameters::draw(ui, &mut slot.effect, rate);
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            Knob::new("Module mix", &mut slot.mix, Scale::linear(0.0, 1.0))
                .unit("%")
                .display_factor(100.0)
                .decimals(0)
                .default_value(Some(1.0))
                .show(ui);
            ui.vertical(|ui| {
                caption(ui, "Module");
                let mut on = !slot.bypass;
                if ui.checkbox(&mut on, "Enabled").changed() {
                    slot.bypass = !on;
                }
                duplicate = ui
                    .add_enabled(!full, egui::Button::new("Duplicate"))
                    .clicked();
            });
        });
    }
    if duplicate {
        let copy = definition.modules[*module].clone();
        definition.modules.insert(*module + 1, copy);
        *module += 1;
    }
    theme::note(
        ui,
        "Feedback FX use gain compensation; Pre/Post/Parallel use uncompensated stereo processing and graph transitions. Block and grain delays are intentional wet-path delays.",
    );
    theme::note(
        ui,
        "Save or load this chain/module as a partial preset in Presets (FX Chain / Module scope).",
    );
}

fn assignment_table(ui: &mut egui::Ui, draft: &mut Settings) {
    theme::heading(ui, "Line assignments");
    let chains = draft.chains.definitions.len();
    let lines = draft.network.lines.count();
    egui::ScrollArea::horizontal().show(ui, |ui| {
        egui::Grid::new("fx_assignment")
            .striped(true)
            .spacing([6.0, 4.0])
            .show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new("No FX").small());
                for c in 0..chains {
                    ui.label(RichText::new(format!("Chain {}", c + 1)).small());
                }
                ui.end_row();
                for l in 0..lines {
                    ui.label(format!("D{}", l + 1));
                    ui.radio_value(&mut draft.chains.lines[l], None, "");
                    for c in 0..chains {
                        let allowed = !draft.chains.definitions[c]
                            .modules
                            .iter()
                            .any(|m| m.effect.external_only());
                        ui.add_enabled_ui(allowed, |ui| {
                            ui.radio_value(&mut draft.chains.lines[l], Some(c), "");
                        });
                    }
                    ui.end_row();
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_effects::Effect;

    fn slot(hz: f32) -> EffectSlot {
        EffectSlot {
            effect: Effect::RingModulation { hz },
            mix: 1.0,
            bypass: false,
        }
    }

    #[test]
    fn module_moves() {
        let mut modules = vec![slot(1.0), slot(2.0), slot(3.0)];
        assert_eq!(move_module(&mut modules, 0, 3), 2);
        let order: Vec<_> = modules
            .iter()
            .map(|s| match s.effect {
                Effect::RingModulation { hz } => hz,
                _ => 0.0,
            })
            .collect();
        assert_eq!(order, vec![2.0, 3.0, 1.0]);
        assert_eq!(move_module(&mut modules, 2, 0), 0);
        assert_eq!(move_module(&mut modules, 9, 0), 9);
    }

    #[test]
    fn deleting_a_chain_remaps_assignments() {
        let mut settings = Settings::default();
        for _ in 0..3 {
            settings.chains.definitions.push(ChainDefinition {
                modules: Vec::new(),
                mix: 1.0,
                bypass: false,
            });
        }
        settings.chains.lines[0] = Some(0);
        settings.chains.lines[1] = Some(1);
        settings.chains.lines[2] = Some(2);
        delete_chain(&mut settings, 1);
        assert_eq!(&settings.chains.lines[..3], &[Some(0), None, Some(1)]);
        assert_eq!(assigned_lines(&settings, 1), vec![2]);
    }
}
