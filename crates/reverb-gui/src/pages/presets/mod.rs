//! Presets: file library, categories, search, favourites, save/import/
//! export/delete, audition and partial apply (design.md §10).
use crate::controllers::preset_library::{Entry, Library, scope_name};
use crate::editor::actions::Actions;
use crate::editor::state::Page;
use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use egui::RichText;
use reverb_presets::{AUDITION_NAMES, Preset, Scope, Settings, audition};
use std::path::PathBuf;

mod browser;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Category {
    All,
    Scope(Scope),
    Favorites,
    Candidates,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Selected {
    File(PathBuf),
    Candidate(usize),
}

pub(super) struct Audition {
    pub(super) name: String,
    pub(super) restore: Settings,
}

pub(crate) struct PresetPage {
    pub(crate) library: Library,
    pub(super) category: Category,
    pub(super) query: String,
    pub(super) selected: Option<Selected>,
    pub(super) save_name: String,
    pub(super) save_scope: Scope,
    pub(super) confirm_overwrite: Option<(String, Preset)>,
    pub(super) confirm_delete: Option<PathBuf>,
    pub(super) audition: Option<Audition>,
    pub(super) loaded: Option<(String, Settings)>,
    pub(super) message: String,
    pub(super) json: String,
    pub(crate) folder_input: String,
}

impl Default for PresetPage {
    fn default() -> Self {
        Self {
            library: Library::default(),
            category: Category::All,
            query: String::new(),
            selected: None,
            save_name: String::new(),
            save_scope: Scope::Full,
            confirm_overwrite: None,
            confirm_delete: None,
            audition: None,
            loaded: None,
            message: String::new(),
            json: String::new(),
            folder_input: String::new(),
        }
    }
}

pub(super) const SCOPES: [Scope; 9] = [
    Scope::Full,
    Scope::Network,
    Scope::Chain,
    Scope::Module,
    Scope::Decay,
    Scope::Spatial,
    Scope::Hybrid,
    Scope::Ir,
    Scope::Modulation,
];

/// What a partial load will replace, shown before applying.
pub(crate) fn target_text(
    scope: Scope,
    chain: usize,
    module: usize,
    settings: &Settings,
) -> String {
    let chains = settings.chains.definitions.len();
    match scope {
        Scope::Full => "Replaces the whole graph including embedded IR (session-only audition ends; host Output Gain / Bypass / Modulation Master Depth unchanged)".into(),
        Scope::Network => {
            "Replaces the network only (lines, engine, delay generator and lengths)".into()
        }
        Scope::Chain if chain < chains => format!("Replaces FX Chain {} only", chain + 1),
        Scope::Module
            if settings
                .chains
                .definitions
                .get(chain)
                .is_some_and(|c| module < c.modules.len()) =>
        {
            format!("Replaces Chain {} / Module {} only", chain + 1, module + 1)
        }
        Scope::Chain | Scope::Module => {
            "Needs a selected chain/module in Effects; nothing will change".into()
        }
        Scope::Decay => "Replaces the Spectral Decay curve only".into(),
        Scope::Spatial => "Replaces spatial coefficients and width only".into(),
        Scope::Hybrid => "Replaces hybrid routing and embedded IR A/B only".into(),
        Scope::Ir => "Replaces applied IR A/B assets, mapping, gain and edit provenance only. Requires an applied Hybrid route; preserves its routing, limits and embedding policy.".into(),
        Scope::Modulation => "Replaces shared modulation sources and routes only (host master depth unchanged)".into(),
    }
}

pub(super) fn apply(
    model: &mut EditorModel,
    name: &str,
    preset: &Preset,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
    audition: bool,
) {
    let base = model.sync.draft.clone();
    match preset.apply(
        &base,
        model.selection.chain,
        model.selection.module,
        snapshot.spec,
    ) {
        Ok(next) => commit(model, name, next, preset.scope(), now, actions, audition),
        Err(e) => {
            model.presets.message = format!("× Not applied ({name}): {e}. Current settings kept.");
        }
    }
}

fn commit(
    model: &mut EditorModel,
    name: &str,
    next: Settings,
    scope: Scope,
    now: f64,
    actions: &mut Actions,
    audition: bool,
) {
    if audition {
        let restore = model
            .presets
            .audition
            .take()
            .map_or_else(|| model.sync.reference().clone(), |a| a.restore);
        model.presets.audition = Some(Audition {
            name: name.into(),
            restore,
        });
    } else {
        model.presets.audition = None;
    }
    model
        .sync
        .commit_now(next.clone(), Some(&mut model.history), now, actions);
    if scope == Scope::Full {
        model.presets.loaded = Some((name.into(), next));
    }
    model.presets.message = format!(
        "{} {name} ({})",
        if audition { "Auditioning" } else { "Applied" },
        scope_name(scope)
    );
    model.set_status(model.presets.message.clone(), now);
}

pub(super) fn candidate(
    model: &mut EditorModel,
    index: usize,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
    audition_mode: bool,
) {
    let Some(settings) = audition(index) else {
        return;
    };
    let name = format!("{} (candidate)", AUDITION_NAMES[index]);
    match settings.prepare(snapshot.spec) {
        Ok(_) => commit(
            model,
            &name,
            settings,
            Scope::Full,
            now,
            actions,
            audition_mode,
        ),
        Err(e) => model.presets.message = format!("× Not applied: {e}"),
    }
}

/// Decode only when explicitly requested, never while drawing the list.
fn apply_file(
    model: &mut EditorModel,
    entry: &Entry,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
    audition: bool,
) {
    match entry.load() {
        Ok(preset) => apply(
            model,
            &entry.name,
            &preset,
            snapshot,
            now,
            actions,
            audition,
        ),
        Err(e) => {
            model.presets.message = format!(
                "× Not applied ({}): {e}. Current settings kept.",
                entry.name
            );
            model.set_status(model.presets.message.clone(), now);
            model.presets.library.scan();
        }
    }
}

/// Header preset menu: current name, favourites and quick loads.
pub(crate) fn quick_menu(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    let label = match &model.presets.loaded {
        Some((name, settings)) if settings == model.sync.reference() => name.clone(),
        Some((name, _)) => format!("{name} *"),
        None => "Custom".into(),
    };
    let mut open_page = false;
    let mut chosen: Option<Entry> = None;
    ui.menu_button(label, |ui| {
        model.presets.library.ensure_scan();
        if ui.button("Browse presets…").clicked() {
            open_page = true;
            ui.close();
        }
        ui.separator();
        let favorites = &model.prefs.prefs.favorites;
        let mut shown = 0;
        // Favourites come first, then a separator before the other presets.
        let mut in_favorites = false;
        for entry in model
            .presets
            .library
            .entries
            .iter()
            .filter(|e| favorites.contains(&e.name))
            .chain(
                model
                    .presets
                    .library
                    .entries
                    .iter()
                    .filter(|e| !favorites.contains(&e.name)),
            )
        {
            if shown >= 20 {
                break;
            }
            let Some(scope) = entry.scope() else { continue };
            shown += 1;
            let favorite = favorites.contains(&entry.name);
            if favorite && !in_favorites {
                crate::widgets::caption(ui, "Favorites");
            } else if !favorite && in_favorites {
                ui.separator();
            }
            in_favorites = favorite;
            if ui
                .button(format!("{}  ·  {}", entry.name, scope_name(scope)))
                .clicked()
            {
                chosen = Some(entry.clone());
                ui.close();
            }
        }
        if model.presets.library.busy() {
            theme::note(ui, "Scanning presets…");
        } else if !model.presets.library.error.is_empty() {
            theme::error(ui, &model.presets.library.error);
        } else if shown == 0 {
            theme::note(ui, "No saved presets yet");
        }
    });
    if open_page {
        model.page = Page::Presets;
    }
    if let Some(entry) = chosen {
        apply_file(model, &entry, snapshot, now, actions, false);
    }
}

pub(crate) fn draw(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    model.presets.library.ensure_scan();
    if let Some(audition) = &model.presets.audition {
        let name = audition.name.clone();
        let mut keep = false;
        let mut revert = false;
        theme::card().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("Auditioning {name}")).color(palette::WARNING));
                keep = ui.button("Keep").clicked();
                revert = ui
                    .button("Revert")
                    .on_hover_text("Return to the settings before the audition")
                    .clicked();
            });
        });
        if keep {
            model.presets.audition = None;
            model.presets.message = format!("Kept {name}");
        } else if revert && let Some(audition) = model.presets.audition.take() {
            model
                .sync
                .commit_now(audition.restore, Some(&mut model.history), now, actions);
            model.presets.message = "Audition reverted".into();
        }
        ui.add_space(8.0);
    }
    let height = ui.available_height();
    if height >= MIN_PINNED_HEIGHT {
        columns(ui, height, model, snapshot, now, actions);
    } else {
        // Too short to pin the actions under a usable list: scroll the page.
        egui::ScrollArea::vertical()
            .id_salt("presets_page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                columns(ui, MIN_PINNED_HEIGHT, model, snapshot, now, actions)
            });
    }
}

/// Page height below which the browser stops pinning its actions.
const MIN_PINNED_HEIGHT: f32 = 420.0;
/// Category buttons (150) plus card margins and stroke.
const CATEGORY_COLUMN_WIDTH: f32 = 176.0;

/// Categories and browser side by side in explicit rects of `height`, so the
/// browser can pin its actions to a known bottom edge.
fn columns(
    ui: &mut egui::Ui,
    height: f32,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    let gap = ui.spacing().item_spacing.x;
    let area = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), height));
    let left = egui::Rect::from_min_size(area.min, egui::vec2(CATEGORY_COLUMN_WIDTH, height));
    let right = egui::Rect::from_min_max(egui::pos2(left.right() + gap, area.top()), area.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| {
        theme::card().show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            egui::ScrollArea::vertical()
                .id_salt("preset_categories")
                .show(ui, |ui| categories(ui, &mut model.presets));
        });
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| {
        theme::card().show(ui, |ui| browser::browser(ui, model, snapshot, now, actions));
    });
    ui.advance_cursor_after_rect(area);
}

fn categories(ui: &mut egui::Ui, page: &mut PresetPage) {
    theme::heading(ui, "Categories");
    let mut item = |ui: &mut egui::Ui, category: Category, label: &str| {
        let selected = page.category == category;
        if ui
            .add_sized([150.0, 26.0], egui::Button::selectable(selected, label))
            .clicked()
        {
            page.category = category;
        }
    };
    item(ui, Category::All, "All presets");
    for scope in SCOPES {
        item(ui, Category::Scope(scope), scope_name(scope));
    }
    item(ui, Category::Favorites, "Favorites");
    item(ui, Category::Candidates, "Audition candidates");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_text_names_the_partial_target() {
        let mut settings = Settings::default();
        assert!(target_text(Scope::Chain, 0, 0, &settings).contains("Needs"));
        settings
            .chains
            .definitions
            .push(reverb_engine::chains::ChainDefinition {
                modules: Vec::new(),
                mix: 1.0,
                bypass: false,
            });
        assert_eq!(
            target_text(Scope::Chain, 0, 0, &settings),
            "Replaces FX Chain 1 only"
        );
        assert!(target_text(Scope::Module, 0, 0, &settings).contains("Needs"));
        assert!(target_text(Scope::Full, 0, 0, &settings).contains("Output Gain"));
    }
}
