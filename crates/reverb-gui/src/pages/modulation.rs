//! Shared sources and bounded feed-forward modulation routes.
use crate::editor::actions::{Actions, HostParam, HostRequest};
use crate::editor::state::Page;
use crate::editor::{EditorModel, Snapshot};
use crate::theme;
use crate::widgets::{Field, caption, top_row};
use reverb_core::modulation::Waveform;
use reverb_effects::StereoParameter;
use reverb_engine::modulation::{FxPath, MAX_ROUTES, MAX_SOURCES, Route, SourceConfig, Target};

const WAVES: [(Waveform, &str); 6] = [
    (Waveform::Sine, "Sine"),
    (Waveform::Triangle, "Triangle"),
    (Waveform::SampleHold, "Sample & Hold"),
    (Waveform::SmoothRandom, "Smooth Random"),
    (Waveform::RandomWalk, "Random Walk"),
    (Waveform::Envelope, "Envelope Follower"),
];

fn wave_name(wave: Waveform) -> &'static str {
    WAVES
        .iter()
        .find(|(kind, _)| *kind == wave)
        .map_or("Unknown", |(_, name)| *name)
}

pub(crate) fn draw(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    actions: &mut Actions,
) {
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Shared modulation");
        let mut depth = snapshot.modulation_depth;
        let response = ui.add_enabled(snapshot.host_control, egui::Slider::new(&mut depth, 0.0..=100.0).text("Master depth").suffix(" %"));
        if response.changed() {
            actions.push_gesture(HostParam::ModulationDepth, HostRequest::SetModulationDepth(depth));
        }
        theme::note(ui, "Master depth is a DAW automation parameter. Matrix and seeds are stored in Full / Modulation presets and project state. All sources free-run while the host is stopped; missing or out-of-range tempo uses the Hz setting.");
    });
    let show_live = snapshot.active
        && !snapshot.pending
        && snapshot.transition_stage == 0
        && model.sync.draft.modulation == snapshot.settings.modulation
        && model.sync.draft.chains == snapshot.settings.chains;
    let draft = &mut model.sync.draft;
    let mut targets = vec![Target::WetInput, Target::WetOutput, Target::WetWidth];
    for (path, assignment) in
        FxPath::ALL
            .into_iter()
            .zip([draft.chains.pre, draft.chains.post, draft.chains.parallel])
    {
        targets.push(Target::ChainMix(path));
        if let Some(chain) = assignment.and_then(|i| draft.chains.definitions.get(i)) {
            for (slot, module) in chain.modules.iter().enumerate() {
                targets.push(Target::ModuleMix { path, slot });
                targets.extend(StereoParameter::for_effect(&module.effect).iter().map(
                    |&parameter| Target::ModuleParameter {
                        path,
                        slot,
                        parameter,
                    },
                ));
            }
        }
    }
    let chains = &draft.chains;
    let config = &mut draft.modulation;
    let mut used_sources = [false; MAX_SOURCES];
    for route in &config.routes {
        if !route.bypass
            && route.depth != 0.0
            && config.target_available(chains, route.target)
            && let Some(used) = used_sources.get_mut(route.source)
        {
            *used = true;
        }
    }
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        ui.horizontal(|ui| {
            theme::heading(ui, "Sources");
            ui.label(format!("{} / {MAX_SOURCES}", config.sources.len()));
            if ui
                .add_enabled(
                    config.sources.len() < MAX_SOURCES,
                    egui::Button::new("+ Add source"),
                )
                .clicked()
            {
                config.sources.push(SourceConfig {
                    seed: 42 + config.sources.len() as u64,
                    ..SourceConfig::default()
                });
            }
        });
        let mut remove = None;
        for (i, source) in config.sources.iter_mut().enumerate() {
            ui.push_id(("source", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Source {}", i + 1));
                    egui::ComboBox::from_id_salt("waveform")
                        .selected_text(wave_name(source.waveform))
                        .show_ui(ui, |ui| {
                            for (wave, name) in WAVES {
                                ui.selectable_value(&mut source.waveform, wave, name);
                            }
                        });
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    ui.label(if used_sources.get(i).copied().unwrap_or(false) {
                        "Assigned"
                    } else {
                        "Idle"
                    });
                });
                if let Some(value) = snapshot
                    .modulation_values
                    .get(i)
                    .copied()
                    .flatten()
                    .filter(|_| show_live)
                {
                    ui.add(
                        egui::ProgressBar::new((value * 0.5 + 0.5).clamp(0.0, 1.0))
                            .text(format!("Source {value:+.3} (before depth)")),
                    );
                } else {
                    ui.label("Live value unavailable / idle");
                }
                top_row(ui, |ui| {
                    if source.waveform == Waveform::Envelope {
                        Field::new("Attack", &mut source.attack_seconds, 0.001..=10.0)
                            .unit("s")
                            .speed(0.001)
                            .show(ui);
                        Field::new("Release", &mut source.release_seconds, 0.001..=10.0)
                            .unit("s")
                            .speed(0.001)
                            .show(ui);
                    } else {
                        Field::new("Rate / fallback", &mut source.rate_hz, 0.001..=20.0)
                            .unit("Hz")
                            .speed(0.01)
                            .show(ui);
                        ui.vertical(|ui| {
                            caption(ui, "Tempo");
                            ui.checkbox(&mut source.tempo_sync, "Host sync");
                        });
                        if source.tempo_sync {
                            Field::new("Beats / cycle", &mut source.beats_per_cycle, 0.0625..=64.0)
                                .speed(0.0625)
                                .show(ui);
                        }
                    }
                    Field::new("Seed", &mut source.seed, 0..=u64::MAX)
                        .speed(1.0)
                        .width(94.0)
                        .show(ui);
                });
            });
            ui.separator();
        }
        if let Some(i) = remove {
            config.remove_source(i);
        }
    });
    let available: Vec<_> = targets
        .iter()
        .copied()
        .filter(|&target| config.target_available(chains, target))
        .collect();
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        ui.horizontal(|ui| {
            theme::heading(ui, "Modulation matrix");
            ui.label(format!("{} / {MAX_ROUTES}", config.routes.len()));
            if ui.add_enabled(!config.sources.is_empty() && config.routes.len() < MAX_ROUTES, egui::Button::new("+ Add route")).clicked() {
                config.routes.push(Route { source: 0, target: Target::WetWidth, depth: 0.25, bypass: false });
            }
        });
        let source_count = config.sources.len();
        let mut remove = None;
        for (i, route) in config.routes.iter_mut().enumerate() {
            ui.push_id(("route", i), |ui| {
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("source").selected_text(format!("Source {}", route.source.saturating_add(1))).show_ui(ui, |ui| {
                        for source in 0..source_count {
                            ui.selectable_value(&mut route.source, source, format!("Source {}", source + 1));
                        }
                    });
                    egui::ComboBox::from_id_salt("target").selected_text(route.target.name()).show_ui(ui, |ui| {
                        for &target in &targets {
                            ui.selectable_value(&mut route.target, target, target.name());
                        }
                    });
                    ui.add(egui::Slider::new(&mut route.depth, -1.0..=1.0).text("Depth"));
                    ui.checkbox(&mut route.bypass, "Bypass");
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                    if !available.contains(&route.target) {
                        ui.label("Dormant target");
                    }
                });
            });
        }
        if let Some(i) = remove {
            config.routes.remove(i);
        }
        theme::note(ui, "Depth is a signed offset: gain/width multipliers clamp to 0–2, chain/slot mix clamps to 0–1; native stereo parameters use fractions of their validated ranges. Slot destinations follow the numbered position in the assigned chain, not an effect identity. Bypassed chains and slots remain bypassed. Feedback coefficients are not targets.");
    });
    if ui.button("Open Effects").clicked() {
        model.page = Page::Effects;
    }
}
