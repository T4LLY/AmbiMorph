//! Network: line configuration, length distribution and a line inspector.
use crate::editor::{EditorModel, Snapshot};
use crate::theme;
use crate::widgets::delay_lines::{self, LineView};
use crate::widgets::{Field, caption, readout, spatial_pad, top_row};
use reverb_core::delay::Distribution;
use reverb_parameters::{DelayLines, DiffusionEngine, ScalarId};

fn engine_note(engine: DiffusionEngine) -> &'static str {
    match engine {
        DiffusionEngine::Matrix => {
            "Matrix: the line outputs are mixed by a feedback matrix before re-entering the lines."
        }
        DiffusionEngine::AllPass => {
            "All-pass: diffusion by all-pass sections; the structure differs from the matrix network."
        }
        DiffusionEngine::Scattering => {
            "Scattering: seeded scattering diffusion; uses the network seed."
        }
    }
}

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    let rate = snapshot.spec.sample_rate();
    let draft = &mut model.sync.draft;
    let selection = &mut model.selection;
    let error = &mut model.sync.error;
    theme::card().show(ui, |ui| draw_controls(ui, draft, error, rate));
    ui.add_space(6.0);
    // Resolve only after the controls: the line count may have changed this frame.
    selection.clamp(draft.network.lines.count(), draft.chains.definitions.len());
    let (resolved, lengths) = resolve_view(&draft.network, rate);
    let views: Vec<LineView> = (0..draft.network.lines.count())
        .map(|i| LineView {
            ms: resolved.as_ref().ok().and_then(|p| p.manual_ms[i]),
            samples: lengths.as_ref().and_then(|l| l.samples().get(i).copied()),
            manual: draft.network.delays.manual_ms[i].is_some(),
            locked: draft.network.delays.locked[i],
            chain: draft.chains.lines[i],
        })
        .collect();
    let max_ms = views.iter().filter_map(|v| v.ms).fold(1.0_f32, f32::max);
    let draw_list = |ui: &mut egui::Ui, selection: &mut crate::editor::state::Selection| {
        theme::card().show(ui, |ui| {
            theme::heading(ui, "Delay lines");
            if let Some((line, additive)) = delay_lines::show(ui, &views, &selection.lines, max_ms)
            {
                selection.click_line(line, additive);
            }
            if let Err(e) = &resolved {
                theme::error(ui, e);
            }
            theme::note(
                ui,
                "Inactive line settings are retained; lengths are rounded to whole samples.",
            );
        });
    };
    let draw_inspector = |ui: &mut egui::Ui,
                          draft: &mut reverb_presets::Settings,
                          selection: &crate::editor::state::Selection| {
        theme::card().show(ui, |ui| {
            let primary = selection.primary_line();
            if selection.lines.len() > 1 {
                inspector_multi(ui, draft, &selection.lines, &resolved);
            } else {
                inspector(
                    ui,
                    draft,
                    primary,
                    rate,
                    resolved.as_ref().ok(),
                    lengths
                        .as_ref()
                        .and_then(|l| l.samples().get(primary).copied()),
                );
            }
        });
    };
    let width = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    if let Some((left, right)) = column_widths(width, gap) {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(left, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(left);
                    draw_list(ui, selection);
                },
            );
            ui.allocate_ui_with_layout(
                egui::vec2(right, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(right);
                    draw_inspector(ui, draft, selection);
                },
            );
        });
    } else {
        draw_list(ui, selection);
        ui.add_space(6.0);
        draw_inspector(ui, draft, selection);
    }
}

fn column_widths(width: f32, gap: f32) -> Option<(f32, f32)> {
    if width < 720.0 {
        return None;
    }
    let right = (width * 0.36).clamp(310.0, 370.0);
    Some((width - gap - right, right))
}

const SEED_WIDTH: f32 = 94.0;
const GENERATOR_FIELD_WIDTH: f32 = 72.0;
const DISTRIBUTION_WIDTH: f32 = 90.0;
/// Narrowest the line-count / engine column may get before the generator
/// controls drop below it instead of sitting to its right.
const NETWORK_COLUMN_MIN: f32 = 400.0;

/// Width of the generator row: Seed, four numeric fields and Distribution.
fn generator_width(gap: f32) -> f32 {
    SEED_WIDTH + 4.0 * GENERATOR_FIELD_WIDTH + DISTRIBUTION_WIDTH + 5.0 * gap
}

/// Left column width when the generator fits beside the network controls.
fn controls_split(width: f32, gap: f32) -> Option<f32> {
    let left = width - generator_width(gap) - 2.0 * gap;
    (left >= NETWORK_COLUMN_MIN).then_some(left)
}

fn draw_controls(
    ui: &mut egui::Ui,
    draft: &mut reverb_presets::Settings,
    error: &mut String,
    rate: f32,
) {
    let gap = ui.spacing().item_spacing.x;
    let Some(left) = controls_split(ui.available_width(), gap) else {
        network_controls(ui, draft, error, rate);
        generator_controls(ui, draft, error, rate);
        return;
    };
    let right = generator_width(gap);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(left, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(left);
                network_controls(ui, draft, error, rate);
            },
        );
        ui.add_space(gap);
        ui.allocate_ui_with_layout(
            egui::vec2(right, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(right);
                generator_controls(ui, draft, error, rate);
            },
        );
    });
}

fn network_controls(
    ui: &mut egui::Ui,
    draft: &mut reverb_presets::Settings,
    error: &mut String,
    rate: f32,
) {
    theme::heading(
        ui,
        &format!(
            "Delay Network  /  {}",
            crate::editor::layout::engine_name(draft.network.engine)
        ),
    );
    ui.horizontal_wrapped(|ui| {
        caption(ui, "Lines");
        let mut requested = draft.network.lines;
        ui.horizontal(|ui| {
            for n in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
                ui.selectable_value(&mut requested, n, n.count().to_string());
            }
        });
        if requested != draft.network.lines {
            let mut candidate = draft.network.clone();
            candidate.lines = requested;
            match candidate.resolved_plan(rate) {
                Ok(_) => draft.network.lines = requested,
                Err(e) => *error = e,
            }
        }
        ui.separator();
        caption(ui, "Engine");
        ui.horizontal(|ui| {
            for engine in [
                DiffusionEngine::Matrix,
                DiffusionEngine::AllPass,
                DiffusionEngine::Scattering,
            ] {
                ui.selectable_value(
                    &mut draft.network.engine,
                    engine,
                    crate::editor::layout::engine_name(engine),
                );
            }
        });
    });
    theme::note(ui, engine_note(draft.network.engine));
    dual_tank_controls(ui, &mut draft.network, rate);
}

/// Auto-length generator: seed, distribution shape and regeneration.
fn generator_controls(
    ui: &mut egui::Ui,
    draft: &mut reverb_presets::Settings,
    error: &mut String,
    rate: f32,
) {
    top_row(ui, |ui| {
        Field::new("Seed", &mut draft.network.delays.seed, 0..=u64::MAX)
            .speed(1.0)
            .width(SEED_WIDTH)
            .tooltip("Generator seed for Auto lengths, reflections and scattering")
            .show(ui);
        Field::new("Size", &mut draft.network.delays.size, 0.1..=10.0)
            .unit("×")
            .speed(0.01)
            .decimals(2)
            .default_value(ScalarId::Size.spec().default)
            .width(GENERATOR_FIELD_WIDTH)
            .show(ui);
        Field::new("Center", &mut draft.network.delays.center_ms, 1.0..=1000.0)
            .unit("ms")
            .speed(0.2)
            .decimals(1)
            .width(GENERATOR_FIELD_WIDTH)
            .show(ui);
        Field::new("Spread", &mut draft.network.delays.spread, 0.0..=1.0)
            .speed(0.005)
            .decimals(3)
            .width(GENERATOR_FIELD_WIDTH)
            .show(ui);
        Field::new(
            "Regularity",
            &mut draft.network.delays.regularity,
            0.0..=1.0,
        )
        .speed(0.005)
        .decimals(3)
        .width(GENERATOR_FIELD_WIDTH)
        .show(ui);
        ui.allocate_ui_with_layout(
            egui::vec2(DISTRIBUTION_WIDTH, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                caption(ui, "Distribution");
                egui::ComboBox::from_id_salt("delay_distribution")
                    .width(80.0)
                    .selected_text(match draft.network.delays.distribution {
                        Distribution::Linear => "Linear",
                        Distribution::Logarithmic => "Log",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut draft.network.delays.distribution,
                            Distribution::Linear,
                            "Linear",
                        );
                        ui.selectable_value(
                            &mut draft.network.delays.distribution,
                            Distribution::Logarithmic,
                            "Log",
                        );
                    });
            },
        );
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("New seed")
            .on_hover_text("Choose a different seed; Auto lines follow it")
            .clicked()
        {
            draft.network.delays.seed = draft.network.delays.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407) >> 1;
        }
        if ui
            .button("Regenerate unlocked")
            .on_hover_text("Writes freshly generated lengths into all unlocked lines (they become manual values)")
            .clicked()
        {
            match draft.network.regenerate(rate) {
                Ok(()) => error.clear(),
                Err(e) => *error = e,
            }
        }
    });
}

fn resolve_view(
    network: &reverb_presets::NetworkSettings,
    rate: f32,
) -> (
    Result<reverb_core::delay::DelayPlan, String>,
    Option<reverb_core::delay::DelayLengths>,
) {
    let resolved = network.resolved_plan(rate);
    let lengths = resolved
        .as_ref()
        .ok()
        .and_then(|plan| plan.lengths(rate, network.lines).ok());
    (resolved, lengths)
}

fn chain_combo(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut Option<usize>,
    chains: &[reverb_engine::chains::ChainDefinition],
) -> bool {
    let before = *value;
    egui::ComboBox::from_id_salt(id)
        .width(118.0)
        .selected_text(value.map_or_else(|| "No FX".into(), |c| format!("Chain {}", c + 1)))
        .show_ui(ui, |ui| {
            ui.selectable_value(value, None, "No FX");
            for (c, chain) in chains.iter().enumerate() {
                if !chain.modules.iter().any(|m| m.effect.external_only()) {
                    ui.selectable_value(value, Some(c), format!("Chain {}", c + 1));
                }
            }
        });
    *value != before
}

fn inspector(
    ui: &mut egui::Ui,
    draft: &mut reverb_presets::Settings,
    line: usize,
    rate: f32,
    resolved: Option<&reverb_core::delay::DelayPlan>,
    samples: Option<usize>,
) {
    theme::heading(ui, &format!("Line {:02}  /  Inspector", line + 1));
    let delays = &mut draft.network.delays;
    let mut ms = resolved.and_then(|p| p.manual_ms[line]).unwrap_or(37.0);
    let mode = if delays.locked[line] {
        "Locked"
    } else if delays.manual_ms[line].is_some() {
        "Manual"
    } else {
        "Auto (generated)"
    };
    top_row(ui, |ui| {
        let response = Field::new("Delay length", &mut ms, 1.0..=1000.0)
            .unit("ms")
            .speed(0.05)
            .decimals(2)
            .width(108.0)
            .tooltip("Editing makes this a manual length")
            .show(ui);
        if response.changed() {
            delays.manual_ms[line] = Some(ms);
        }
        readout(
            ui,
            "Samples",
            samples.map_or_else(|| "—".into(), |s| format!("{s} @ {:.0} Hz", rate)),
        );
    });
    top_row(ui, |ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(150.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                caption(ui, "Lock / Auto");
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut delays.locked[line], "Lock").changed()
                        && delays.locked[line]
                    {
                        delays.manual_ms[line] = Some(ms);
                    }
                    if ui
                        .button("Auto")
                        .on_hover_text("Return to the generated length")
                        .clicked()
                    {
                        delays.manual_ms[line] = None;
                        delays.locked[line] = false;
                    }
                    ui.label(mode);
                });
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(120.0, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                caption(ui, "FX assignment");
                let chains = &draft.chains.definitions;
                chain_combo(ui, "inspector_chain", &mut draft.chains.lines[line], chains);
            },
        );
    });
    ui.add_space(6.0);
    let spatial = &mut draft.spatial;
    top_row(ui, |ui| {
        for (label, values) in [
            ("Input L / R", &mut spatial.input[line]),
            ("Output L / R", &mut spatial.output[line]),
        ] {
            ui.allocate_ui_with_layout(
                egui::vec2(126.0, 0.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    caption(ui, label);
                    ui.horizontal(|ui| {
                        for (ch, name) in ["L", "R"].into_iter().enumerate() {
                            ui.add_sized(
                                [56.0, 24.0],
                                egui::DragValue::new(&mut values[ch])
                                    .range(-1.0..=1.0)
                                    .speed(0.01)
                                    .max_decimals(2)
                                    .prefix(format!("{name} ")),
                            );
                        }
                    });
                    spatial_pad::show(ui, label, values, 84.0);
                },
            );
        }
    });
    theme::note(
        ui,
        "Input and output coefficients are independent; the pad is an auxiliary control, not a pan law.",
    );
}

fn inspector_multi(
    ui: &mut egui::Ui,
    draft: &mut reverb_presets::Settings,
    lines: &[usize],
    resolved: &Result<reverb_core::delay::DelayPlan, String>,
) {
    let names: Vec<String> = lines.iter().map(|l| format!("D{}", l + 1)).collect();
    theme::heading(ui, &format!("{} lines  /  Bulk edit", lines.len()));
    theme::note(ui, names.join(", "));
    ui.horizontal_wrapped(|ui| {
        if ui.button("Lock all").clicked() {
            for &l in lines {
                if let Ok(plan) = resolved {
                    draft.network.delays.manual_ms[l] = plan.manual_ms[l];
                }
                draft.network.delays.locked[l] = true;
            }
        }
        if ui.button("Unlock all").clicked() {
            for &l in lines {
                draft.network.delays.locked[l] = false;
            }
        }
        if ui.button("Auto all").clicked() {
            for &l in lines {
                draft.network.delays.manual_ms[l] = None;
                draft.network.delays.locked[l] = false;
            }
        }
    });
    ui.vertical(|ui| {
        caption(ui, "Assign FX chain to all selected lines");
        let mut common = draft.chains.lines[lines[0]];
        let chains = &draft.chains.definitions;
        if chain_combo(ui, "bulk_chain", &mut common, chains) {
            for &l in lines {
                draft.chains.lines[l] = common;
            }
        }
    });
}

fn dual_tank_controls(ui: &mut egui::Ui, network: &mut reverb_presets::NetworkSettings, rate: f32) {
    let mut enabled = network.dual_tank.is_some();
    if ui.checkbox(&mut enabled, "Main Dual Tank").changed() {
        network.dual_tank = enabled.then(reverb_presets::DualTankSettings::default);
    }
    if let Some(tank) = &mut network.dual_tank {
        top_row(ui, |ui| {
            Field::new("B Seed", &mut tank.seed, 0..=u64::MAX)
                .speed(1.0)
                .width(100.0)
                .show(ui);
            Field::new("B Size", &mut tank.size_ratio, 0.5..=2.0)
                .unit("×")
                .speed(0.01)
                .decimals(2)
                .width(80.0)
                .show(ui);
            Field::new("B Balance", &mut tank.balance, 0.0..=1.0)
                .speed(0.01)
                .decimals(2)
                .width(80.0)
                .show(ui);
        });
        theme::note(
            ui,
            "Line graph and manual lengths: Tank A. Both tanks share line count, engine, decay, spatial and FX assignments.",
        );
        match network.secondary_lengths(rate) {
            Ok(Some(lengths)) => {
                let ms: Vec<String> = lengths
                    .samples()
                    .iter()
                    .map(|&n| format!("{:.1}", n as f32 * 1000.0 / rate))
                    .collect();
                theme::note(ui, format!("Tank B delays (ms): {}", ms.join(" / ")));
            }
            Err(error) => theme::note(ui, error),
            Ok(None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_columns_fit_or_stack() {
        assert!(column_widths(600.0, 8.0).is_none());
        for width in [720.0, 860.0, 1100.0, 1600.0] {
            let (left, right) = column_widths(width, 8.0).unwrap();
            assert!(left >= 400.0 && (310.0..=370.0).contains(&right));
            assert!((left + right + 8.0 - width).abs() < 0.01);
        }
    }

    #[test]
    fn generator_sits_beside_network_controls_when_it_fits() {
        let gap = 8.0;
        let needed = NETWORK_COLUMN_MIN + generator_width(gap) + 2.0 * gap;
        assert!(controls_split(needed - 1.0, gap).is_none());
        let left = controls_split(needed, gap).unwrap();
        assert!((left - NETWORK_COLUMN_MIN).abs() < 0.01);
        let left = controls_split(1040.0, gap).unwrap();
        assert!((left + generator_width(gap) + 2.0 * gap - 1040.0).abs() < 0.01);
    }

    #[test]
    fn changing_line_count_rebuilds_view_and_clamps_selection() {
        let mut settings = reverb_presets::Settings::default();
        let mut selection = crate::editor::state::Selection::default();
        for lines in [
            DelayLines::Eight,
            DelayLines::Sixteen,
            DelayLines::Four,
            DelayLines::Eight,
            DelayLines::Sixteen,
        ] {
            selection.click_line(settings.network.lines.count() - 1, false);
            settings.network.lines = lines;
            selection.clamp(lines.count(), 0);
            let (plan, lengths) = resolve_view(&settings.network, 48_000.0);
            let plan = plan.unwrap();
            let lengths = lengths.unwrap();
            assert_eq!(lengths.samples().len(), lines.count());
            for i in 0..lines.count() {
                assert!(plan.manual_ms[i].is_some());
                assert!(lengths.samples()[i] > 0);
            }
            assert!(selection.primary_line() < lines.count());
        }
    }
}
