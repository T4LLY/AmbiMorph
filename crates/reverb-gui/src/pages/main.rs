//! Main: Spectral Decay direct editing, early reflections, wet input, Freeze.
use crate::editor::actions::Actions;
use crate::editor::{EditorModel, Snapshot};
use crate::theme::{self, palette};
use crate::widgets::decay_curve::{self, max_hz, shape_name};
use crate::widgets::{Field, Knob, Scale, caption};
use egui::RichText;
use reverb_core::decay::{DecayPoint, Shape};
use reverb_parameters::{MAX_DECAY_POINTS, ScalarId};
use reverb_presets::Reflections;

pub(crate) fn draw(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    actions: &mut Actions,
) {
    egui::CollapsingHeader::new("Offline RT60 / response measurement")
        .default_open(model.diagnostics.busy() || model.diagnostics.response.is_some())
        .show(ui, |ui| {
            super::diagnostics::response_controls(ui, model, snapshot)
        });
    let measured = model.diagnostics.response.as_ref().filter(|report| {
        report.seconds == model.diagnostics.seconds
            && report.matches(&model.sync.draft, snapshot.spec, snapshot.modulation_depth)
    });
    let rate = snapshot.spec.sample_rate();
    let draft = &mut model.sync.draft;
    let selected = &mut model.selection.decay_point;
    if selected.is_some_and(|i| i >= draft.decay.points.len()) {
        *selected = None;
    }
    theme::card().show(ui, |ui| {
        ui.horizontal(|ui| {
            theme::heading(ui, "Spectral Decay  /  Target RT60");
            ui.label(
                RichText::new(format!(
                    "{} / {MAX_DECAY_POINTS} points",
                    draft.decay.points.len()
                ))
                .small()
                .color(palette::TEXT_DIM),
            );
        });
        decay_curve::show(ui, &mut draft.decay, rate, selected, 280.0, measured.map(|r| r.bands.as_slice()));
        ui.horizontal_wrapped(|ui| {
            let add = ui.add_enabled(
                draft.decay.points.len() < MAX_DECAY_POINTS,
                egui::Button::new("+ Add point"),
            );
            if add.clicked() {
                draft.decay.points.push(DecayPoint {
                    shape: Shape::Bell,
                    frequency: 1000.0,
                    ratio: 1.0,
                    q: 0.707,
                    bypass: false,
                });
                *selected = Some(draft.decay.points.len() - 1);
            }
            if draft.decay.points.len() >= MAX_DECAY_POINTS {
                theme::warning(ui, "Point limit reached");
            }
            theme::note(
                ui,
                "Green: target RT60. Blue segments: offline band estimates when available, not a continuous measured curve.",
            );
        });
    });
    ui.add_space(8.0);
    theme::card().show(ui, |ui| {
        match *selected {
            Some(i) => {
                theme::heading(ui, &format!("Selected point {:02}", i + 1));
                let base = draft.decay.seconds;
                let point = &mut draft.decay.points[i];
                let mut remove = false;
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        caption(ui, "Shape");
                        egui::ComboBox::from_id_salt("decay_shape")
                            .width(120.0)
                            .selected_text(shape_name(point.shape))
                            .show_ui(ui, |ui| {
                                for shape in [Shape::Bell, Shape::LowShelf, Shape::HighShelf] {
                                    ui.selectable_value(&mut point.shape, shape, shape_name(shape));
                                }
                            });
                    });
                    Field::new("Frequency", &mut point.frequency, 20.0..=max_hz(rate))
                        .unit("Hz")
                        .speed(5.0)
                        .decimals(1)
                        .show(ui);
                    Field::new("Decay ratio", &mut point.ratio, 0.01..=10.0)
                        .unit("×")
                        .speed(0.005)
                        .decimals(3)
                        .default_value(ScalarId::DecayRatio.spec().default)
                        .tooltip("Band target = base Decay × ratio")
                        .show(ui);
                    Field::new("Q", &mut point.q, 0.1..=20.0)
                        .speed(0.01)
                        .decimals(3)
                        .default_value(ScalarId::EqQ.spec().default)
                        .show(ui);
                    ui.vertical(|ui| {
                        caption(ui, "Band target");
                        ui.label(format!("{:.2} s", (base * point.ratio).min(120.0)));
                    });
                    ui.vertical(|ui| {
                        caption(ui, "State");
                        ui.checkbox(&mut point.bypass, "Bypass");
                    });
                    ui.vertical(|ui| {
                        caption(ui, " ");
                        remove = ui.button("Remove point").clicked();
                    });
                });
                if remove {
                    draft.decay.points.remove(i);
                    *selected = None;
                }
            }
            None => {
                theme::heading(ui, "Decay points");
                theme::note(
                    ui,
                    "Select a point on the graph to edit it numerically. Double-click the graph to add a point; drag to move; wheel changes Q; right-click for shape, bypass and delete.",
                );
            }
        }
    });
    ui.add_space(8.0);
    ui.columns_const(|[left, right]| {
        theme::card().show(left, |ui| {
            ui.set_min_height(150.0);
            theme::heading(ui, "Early Reflections");
            ui.horizontal(|ui| {
                for (mode, label) in [
                    (Reflections::Off, "Off"),
                    (Reflections::MultiTap, "Multi-tap"),
                    (Reflections::Geometric, "Geometric"),
                ] {
                    ui.selectable_value(&mut draft.reflections, mode, label);
                }
            });
            theme::note(
                ui,
                match draft.reflections {
                    Reflections::Off => "No early reflection taps.",
                    Reflections::MultiTap => {
                        "Trial generator: 16 taps, 5–80 ms, seeded by the network seed."
                    }
                    Reflections::Geometric => "Trial first-order 6 × 5 × 3 m audition room.",
                },
            );
            ui.horizontal(|ui| {
                Knob::new("Late send", &mut draft.late_send, Scale::linear(0.0, 1.0))
                    .unit("%")
                    .display_factor(100.0)
                    .decimals(0)
                    .enabled(draft.reflections != Reflections::Off)
                    .tooltip("Amount of the early taps sent into the late network")
                    .show(ui);
            });
        });
        theme::card().show(right, |ui| {
            ui.set_min_height(150.0);
            theme::heading(ui, "Reverb Engine");
            ui.label(
                RichText::new(format!(
                    "FDN  /  {}  /  {} lines",
                    crate::editor::layout::engine_name(draft.network.engine),
                    draft.network.lines.count()
                ))
                .color(palette::TEXT_DIM),
            );
            ui.horizontal(|ui| {
                Knob::new(
                    "Wet input",
                    &mut draft.input_gain_db,
                    Scale::linear(-60.0, 12.0),
                )
                .unit("dB")
                .decimals(1)
                .default_value(ScalarId::InputGain.spec().default)
                .tooltip("Gain into the wet path. Applied when the gesture ends.")
                .show(ui);
                ui.vertical(|ui| {
                    caption(ui, "Freeze (experimental, live)");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut actions.freeze, 0, "Off");
                        ui.selectable_value(&mut actions.freeze, 1, "Static");
                        ui.selectable_value(&mut actions.freeze, 2, "Dynamic");
                    });
                    match snapshot.freeze_status {
                        3 => theme::error(ui, "Freeze rejected: incompatible configuration"),
                        1 | 2 if snapshot.pending => {
                            theme::warning(ui, "Graph change queued until Freeze is released")
                        }
                        1 => theme::note(ui, "Static Freeze active"),
                        2 => theme::note(ui, "Dynamic Freeze active"),
                        _ if actions.freeze != 0 => {
                            theme::note(ui, "Waiting for Freeze transition…")
                        }
                        _ => theme::note(ui, "Graph changes wait until Freeze is released."),
                    }
                });
            });
        });
    });
}
