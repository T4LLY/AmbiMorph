//! Common header, macros, tabs, banners and status bar (design.md §2).
use super::actions::{Actions, HostParam, HostRequest};
use super::state::Page;
use super::synchronization::Phase;
use super::{EditorModel, Snapshot};
use crate::pages;
use crate::theme::{self, palette};
use crate::widgets::{KNOB_WIDTH, Knob, Scale};
use egui::RichText;
use reverb_core::audio::BusLayout;
use reverb_parameters::{DiffusionEngine, ScalarId};

pub(crate) fn engine_name(engine: DiffusionEngine) -> &'static str {
    match engine {
        DiffusionEngine::Matrix => "Matrix",
        DiffusionEngine::AllPass => "All-pass",
        DiffusionEngine::Scattering => "Scattering",
    }
}

pub(crate) fn header(
    model: &mut EditorModel,
    ui: &mut egui::Ui,
    snapshot: &Snapshot<'_>,
    now: f64,
    actions: &mut Actions,
) {
    egui::Sides::new().show(
        ui,
        |ui| {
            ui.label(RichText::new("AmbiMorph").size(24.0).strong().color(palette::TEXT));
            ui.label(
                RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                    .small()
                    .color(palette::TEXT_DIM),
            );
        },
        |ui| {
            let bypass = snapshot.bypass;
            let label = if bypass { "Bypass: ON" } else { "Bypass: off" };
            let button = egui::Button::selectable(bypass, label);
            let response = ui
                .add_enabled(snapshot.host_control, button)
                .on_hover_text("Host bypass parameter (automatable)")
                .on_disabled_hover_text("Host parameter control is not available");
            if response.clicked() {
                actions.push_gesture(HostParam::Bypass, HostRequest::SetBypass(!bypass));
            }
            let redo = ui
                .add_enabled(model.history.can_redo(), egui::Button::new("Redo"))
                .on_hover_text("Ctrl+Shift+Z / Ctrl+Y");
            if redo.clicked() {
                model.redo(snapshot, now, actions);
            }
            let undo = ui
                .add_enabled(model.history.can_undo(), egui::Button::new("Undo"))
                .on_hover_text("Ctrl+Z");
            if undo.clicked() {
                model.undo(snapshot, now, actions);
            }
            let ab = if model.history.has_b() { "Swap A/B" } else { "A/B" };
            if ui
                .button(ab)
                .on_hover_text("First press stores the current settings; later presses swap them with the current settings")
                .clicked()
            {
                model.swap_ab(snapshot, now, actions);
            }
            pages::presets::quick_menu(ui, model, snapshot, now, actions);
        },
    );
    ui.add_space(4.0);
    macros(model, ui, snapshot, actions);
    ui.horizontal_wrapped(|ui| {
        for (page, label) in Page::ALL {
            let selected = model.page == page;
            let text = RichText::new(label).color(if selected {
                palette::ACCENT
            } else {
                palette::TEXT
            });
            if ui
                .add(egui::Button::selectable(selected, text).min_size(egui::vec2(72.0, 28.0)))
                .clicked()
            {
                model.page = page;
            }
        }
    });
}

fn macros(
    model: &mut EditorModel,
    ui: &mut egui::Ui,
    snapshot: &Snapshot<'_>,
    actions: &mut Actions,
) {
    let loaded = [0, 1].map(|slot| model.ir.hybrid_asset(slot).is_some());
    let draft = &mut model.sync.draft;
    let spec = |id: ScalarId| id.spec();
    let width = macro_cell_width(
        ui.available_width(),
        MACRO_KNOBS,
        ui.spacing().item_spacing.x,
    );
    // Signal-flow order: wet input, reverb shape, convolution, then mix and output.
    ui.horizontal_wrapped(|ui| {
        Knob::new(
            "Wet input",
            &mut draft.input_gain_db,
            Scale::linear(-60.0, 12.0),
        )
        .unit("dB")
        .decimals(1)
        .default_value(spec(ScalarId::InputGain).default)
        .tooltip("Gain into the wet path. Applied when the gesture ends.")
        .width(width)
        .show(ui);
        Knob::new(
            "Pre-delay",
            &mut draft.pre_delay_ms,
            Scale::linear(0.0, 500.0),
        )
        .unit("ms")
        .decimals(1)
        .default_value(spec(ScalarId::PreDelay).default)
        .tooltip("Applied when the gesture ends (graph transition).")
        .width(width)
        .show(ui);
        Knob::new(
            "Size",
            &mut draft.network.delays.size,
            Scale::log(0.1, 10.0),
        )
        .unit("×")
        .decimals(2)
        .default_value(spec(ScalarId::Size).default)
        .tooltip(
            "Scales generated (Auto) delay lengths; manual and locked lines keep their values.",
        )
        .width(width)
        .show(ui);
        Knob::new("Decay", &mut draft.decay.seconds, Scale::log(0.1, 120.0))
            .unit("s")
            .decimals(2)
            .default_value(spec(ScalarId::Decay).default)
            .tooltip("Base RT60 target. Applied when the gesture ends.")
            .width(width)
            .show(ui);
        Knob::new("Width", &mut draft.spatial.width, Scale::linear(0.0, 2.0))
            .unit("×")
            .decimals(2)
            .default_value(spec(ScalarId::Width).default.map(|percent| percent / 100.0))
            .tooltip("Stereo width of the wet signal. Applied when the gesture ends.")
            .width(width)
            .show(ui);
        Knob::new("Late send", &mut draft.late_send, Scale::linear(0.0, 1.0))
            .unit("%")
            .display_factor(100.0)
            .decimals(0)
            .enabled(draft.reflections != reverb_presets::Reflections::Off)
            .tooltip("Amount of early reflections sent into the late network")
            .width(width)
            .show(ui);
        pages::hybrid::macro_knobs(ui, &mut model.hybrid, &mut model.route_view, loaded, width);
        Knob::new("Mix", &mut draft.mix, Scale::linear(0.0, 100.0))
            .unit("%")
            .decimals(1)
            .default_value(spec(ScalarId::Mix).default)
            .tooltip("Dry/Wet mix. Applied continuously while dragging.")
            .width(width)
            .show(ui);
        if model.host_gesture != Some(HostParam::OutputGain) {
            model.output_gain = snapshot.gain;
        }
        let out = Knob::new("Output", &mut model.output_gain, Scale::linear(-60.0, 12.0))
            .unit("dB")
            .decimals(1)
            .default_value(spec(ScalarId::OutputGain).default)
            .enabled(snapshot.host_control)
            .tooltip("Host output gain parameter (automatable)")
            .width(width)
            .show(ui);
        if out.drag_started {
            actions.host.push(HostRequest::Begin(HostParam::OutputGain));
            model.host_gesture = Some(HostParam::OutputGain);
        }
        if out.changed {
            if model.host_gesture == Some(HostParam::OutputGain) {
                actions
                    .host
                    .push(HostRequest::SetOutputGain(model.output_gain));
            } else {
                actions.push_gesture(
                    HostParam::OutputGain,
                    HostRequest::SetOutputGain(model.output_gain),
                );
            }
        }
        if out.drag_stopped && model.host_gesture == Some(HostParam::OutputGain) {
            actions.host.push(HostRequest::End(HostParam::OutputGain));
            model.host_gesture = None;
        }
    });
}

/// Knobs in the header row (including the two hybrid knobs).
const MACRO_KNOBS: usize = 10;

/// Cell width that spreads `count` knobs evenly across `available`. When they
/// do not fit at the default width they wrap into balanced rows, each of which
/// still spans the full width.
fn macro_cell_width(available: f32, count: usize, gap: f32) -> f32 {
    let fit = (((available + gap) / (KNOB_WIDTH + gap)).floor() as usize).clamp(1, count);
    let rows = count.div_ceil(fit);
    let per_row = count.div_ceil(rows);
    ((available - (per_row - 1) as f32 * gap) / per_row as f32)
        .floor()
        .max(KNOB_WIDTH)
}

/// Errors and notices above the page, with a textual marker.
pub(crate) fn banners(model: &mut EditorModel, ui: &mut egui::Ui) {
    if !model.sync.error.is_empty() {
        ui.horizontal_wrapped(|ui| {
            theme::error(ui, &format!("Not applied: {}", model.sync.error));
            if ui.small_button("Revert edit").clicked() {
                model.sync.discard();
            }
        });
    }
    if !model.sync.notice.is_empty() {
        ui.horizontal_wrapped(|ui| {
            theme::warning(ui, &model.sync.notice);
            if ui.small_button("Dismiss").clicked() {
                model.sync.notice.clear();
            }
        });
    }
}

pub(crate) fn status_bar(model: &mut EditorModel, ui: &mut egui::Ui, snapshot: &Snapshot<'_>) {
    let phase = model.sync.phase(snapshot.pending);
    let (marker, text, color) = match phase {
        Phase::Active if !snapshot.active => ("•", "Stored / DSP inactive", palette::TEXT_DIM),
        Phase::Active => ("•", "Applied", palette::ACCENT),
        Phase::Editing => ("•", "Editing", palette::WARNING),
        Phase::Validating => ("•", "Validating…", palette::WARNING),
        Phase::Committing => ("•", "Sending…", palette::WARNING),
        Phase::Queued => ("•", "Preparing / waiting for transition", palette::WARNING),
        Phase::Rejected => ("×", "Rejected (previous settings kept)", palette::ERROR),
    };
    let active = snapshot.accepted;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{marker} {text}")).color(color))
            .on_hover_text("Editor draft vs. host/audio configuration");
        ui.separator();
        ui.label(format!(
            "FDN / {} / {} lines",
            engine_name(active.network.engine),
            active.network.lines.count()
        ))
        .on_hover_text("Last audio-acknowledged configuration (not the draft)");
        if snapshot.pending {
            ui.label(format!(
                "Requested: {} lines",
                snapshot.settings.network.lines.count()
            ));
        }
        if snapshot.freeze_status == 1 || snapshot.freeze_status == 2 {
            ui.separator();
            ui.label(RichText::new("Freeze").color(palette::SECONDARY))
                .on_hover_text("Queued graph changes wait until Freeze is released");
        }
        if snapshot.active && snapshot.transition_stage != 0 {
            ui.separator();
            ui.label(crate::widgets::meter::transition_name(
                snapshot.transition_stage,
            ));
        }
        ui.separator();
        if snapshot.measure {
            ui.label(format!("CPU {:.1}%", snapshot.load * 100.0));
        } else {
            ui.label("CPU —")
                .on_hover_text("Enable measurement in Performance");
        }
        ui.separator();
        ui.label(format!(
            "{:.1} kHz{}",
            snapshot.spec.sample_rate() / 1000.0,
            if snapshot.active {
                ""
            } else {
                " (preview, inactive)"
            }
        ));
        ui.separator();
        ui.label(match snapshot.spec.layout() {
            BusLayout::MonoToStereo => "Mono › Stereo",
            BusLayout::StereoToStereo => "Stereo",
        });
        ui.separator();
        ui.label("Latency 0 smp").on_hover_text(
            "Reported added latency. Pre-delay and wet delays are intentional and not compensated.",
        );
        if !snapshot.message.is_empty() {
            ui.separator();
            ui.label(RichText::new(snapshot.message).color(palette::TEXT_DIM));
        }
        if !model.status.is_empty() {
            ui.separator();
            ui.label(RichText::new(&model.status).color(palette::TEXT_DIM));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_knobs_fill_the_row_and_wrap_into_balanced_rows() {
        let gap = 8.0;
        let row = |available: f32| {
            let width = macro_cell_width(available, MACRO_KNOBS, gap);
            let per_row = ((available + gap) / (width + gap)).floor() as usize;
            (width, per_row.min(MACRO_KNOBS))
        };
        // Wide: one row spanning the width (no gap on the right).
        let (width, per_row) = row(1060.0);
        assert_eq!(per_row, 10);
        assert!(1060.0 - (10.0 * width + 9.0 * gap) < 10.0);
        // Narrow: two rows of five, each spanning the width.
        let (width, per_row) = row(828.0);
        assert_eq!(per_row, 5);
        assert!(828.0 - (5.0 * width + 4.0 * gap) < 5.0);
        // Never narrower than the default knob cell.
        assert!(macro_cell_width(100.0, MACRO_KNOBS, gap) >= KNOB_WIDTH);
    }
}
