//! Convolution route controls and advanced preparation settings.
use super::*;
use crate::theme;
use crate::widgets::{Knob, Scale, caption, routing, top_row};

const IR_ROUTES: [(IrRoute, &str); 5] = [
    (IrRoute::AOnly, "A"),
    (IrRoute::BOnly, "B"),
    (IrRoute::Parallel, "A + B"),
    (IrRoute::AThenB, "A › B"),
    (IrRoute::BThenA, "B › A"),
];

fn ir_route_label(route: Option<IrRoute>) -> &'static str {
    IR_ROUTES
        .iter()
        .find(|(r, _)| Some(*r) == route)
        .map_or("Select…", |(_, label)| label)
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    ui.vertical(|ui| {
        ui.label(label);
        ui.add_sized(
            [155.0, 24.0],
            egui::TextEdit::singleline(value).hint_text(hint),
        );
    });
}

pub(crate) fn draw_header(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    if let Some(result) = model.hybrid.alignment_job.as_ref().and_then(IrJob::poll) {
        model.hybrid.alignment_job = None;
        match result {
            Ok(result) => model.hybrid.alignment_result = Some(result),
            Err(error) => model.hybrid.error = error,
        }
    }
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Convolution / Hybrid");
        ui.horizontal_wrapped(|ui| {
            for route in Route::ALL {
                ui.selectable_value(&mut model.route_view, route, route.label());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut model.hybrid.auto_apply, "Auto apply IR and routing");
            if ui
                .add_enabled(
                    snapshot.active && snapshot.freeze_request == 0 && !snapshot.pending,
                    egui::Button::new("Apply live audition"),
                )
                .on_disabled_hover_text(
                    "Activate audio, release Freeze and let the pending transition finish first",
                )
                .clicked()
            {
                apply_form(model);
            }
        });
        if !model.hybrid.error.is_empty() {
            theme::error(ui, &model.hybrid.error);
        }
        routing::show(ui, model.route_view, 105.0);
    });
}

pub(crate) fn draw_settings(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    theme::card().show(ui, |ui| {
        theme::heading(ui, "IR routing");
        ui.horizontal(|ui| {
            caption(ui, "A / B");
            egui::ComboBox::from_id_salt("ir_route")
                .width(96.0)
                .selected_text(ir_route_label(model.hybrid.ir_route))
                .show_ui(ui, |ui| {
                    for (route, label) in IR_ROUTES {
                        ui.selectable_value(&mut model.hybrid.ir_route, Some(route), label);
                    }
                });
        });
        for i in 0..2 {
            ui.horizontal_wrapped(|ui| {
                let name = if i == 0 { "IR A" } else { "IR B" };
                let info = model.ir.hybrid_asset(i).map_or_else(
                    || "No current rendered asset".into(),
                    |a| {
                        format!(
                            "{} ch / {} frames / {} Hz",
                            a.channels().len(),
                            a.frames(),
                            a.sample_rate()
                        )
                    },
                );
                ui.label(format!("{name}: {info}"));
                let mapping = &mut model.hybrid.mapping[i];
                egui::ComboBox::from_id_salt(("mapping", i))
                    .selected_text(mapping.as_str())
                    .show_ui(ui, |ui| {
                        for (value, label) in [
                            ("auto", "Auto (by channel count)"),
                            ("stereo:0,0", "Mono IR / both inputs"),
                            ("stereo:0,1", "Stereo L/R"),
                            ("mono:0,0", "Left input / mono IR"),
                            ("mono:0,1", "Left input / stereo IR"),
                            ("true:0,1,2,3", "True stereo LL LR RL RR"),
                        ] {
                            ui.selectable_value(mapping, value.into(), label);
                        }
                    });
            });
        }
        if model.route_view == Route::ErTail {
            top_row(ui, |ui| {
                let f = &mut model.hybrid;
                field(ui, "ER start (ms)", &mut f.er_start, "0 = retain direct");
                field(ui, "ER end (ms)", &mut f.er_end, "exclusive end");
                field(ui, "ER fade (ms)", &mut f.er_fade, "positive duration");
                field(
                    ui,
                    "FDN input delay (ms)",
                    &mut f.tail_delay,
                    "0 = no delay",
                );
            });
            top_row(ui, |ui| {
                field(
                    ui,
                    "Onset threshold (dB)",
                    &mut model.hybrid.onset_db,
                    "negative dB",
                );
                field(
                    ui,
                    "Maximum FDN gain",
                    &mut model.hybrid.maximum_gain,
                    "positive linear gain",
                );
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        model.hybrid.alignment_job.is_none(),
                        egui::Button::new("Measure ER/Tail alignment"),
                    )
                    .clicked()
                {
                    match start_alignment(model, snapshot.spec) {
                        Ok(job) => {
                            model.hybrid.alignment_job = Some(job);
                            model.hybrid.alignment_result = None;
                            model.hybrid.error.clear();
                        }
                        Err(error) => model.hybrid.error = error,
                    }
                }
                if let Some(job) = &model.hybrid.alignment_job {
                    ui.label(format!("Probe work: {}", job.progress()));
                    if ui.button("Cancel probe").clicked() {
                        job.cancel();
                    }
                }
                if let Some(result) = model.hybrid.alignment_result {
                    ui.label(format!(
                        "Measured snapshot: {} ms / {:.3} gain",
                        result.tail_delay_ms, result.fdn_gain
                    ));
                    if ui.button("Use estimate").clicked() {
                        model.hybrid.tail_delay = result.tail_delay_ms.to_string();
                        model.hybrid.fdn_gain = result.fdn_gain.to_string();
                        model.hybrid.alignment_result = None;
                    }
                }
            });
        }
        egui::CollapsingHeader::new("Advanced: preparation, mapping and resource limits").show(
            ui,
            |ui| {
                model.ir.limits.show(ui);
                ui.horizontal_wrapped(|ui| {
                    ui.label("FFT plan (zero added latency)");
                    for (name, plan) in [
                        ("Balanced", "16,64,256,1024,4096"),
                        ("Short IR", "16,64,256"),
                        ("Long IR", "16,64,256,1024,4096,8192"),
                    ] {
                        ui.selectable_value(&mut model.hybrid.partitions, plan.into(), name);
                    }
                });
                top_row(ui, |ui| {
                    let f = &mut model.hybrid;
                    field(ui, "FFT partitions", &mut f.partitions, "e.g. 16,64,256");
                    field(ui, "SRC radius", &mut f.radius, "e.g. 16");
                    field(
                        ui,
                        "FFT buffer bytes / graph",
                        &mut f.buffer_bytes,
                        "e.g. 8388608",
                    );
                    for (i, mapping) in f.mapping.iter_mut().enumerate() {
                        field(
                            ui,
                            if i == 0 {
                                "A mapping override"
                            } else {
                                "B mapping override"
                            },
                            mapping,
                            "auto or explicit indices",
                        );
                    }
                    field(ui, "FDN gain (linear)", &mut f.fdn_gain, "1");
                    field(ui, "IR gain (linear)", &mut f.ir_gain, "1");
                    field(
                        ui,
                        "Retirement fade (ms)",
                        &mut f.retirement_fade,
                        "blank = host fade",
                    );
                    field(
                        ui,
                        "Retirement hold (ms)",
                        &mut f.retirement_hold,
                        "blank = no hold",
                    );
                    field(
                        ui,
                        "Live router bytes",
                        &mut f.live_buffer_bytes,
                        "blank = per graph only",
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("SRC gain policy");
                    ui.selectable_value(&mut model.hybrid.area_gain, Some(false), "Waveform");
                    ui.selectable_value(&mut model.hybrid.area_gain, Some(true), "Impulse area");
                });
            },
        );
        if ui
            .checkbox(
                &mut model.hybrid.embed_in_state,
                "Embed IR samples and edit recipe in DAW / presets",
            )
            .changed()
            && model.hybrid.embed_in_state
            && model.hybrid.embedded_bytes.is_empty()
        {
            model.hybrid.embedded_bytes = "1048576".into();
        }
        if model.hybrid.embed_in_state {
            field(
                ui,
                "Decoded embedded IR bytes",
                &mut model.hybrid.embedded_bytes,
                "explicit byte limit",
            );
        }
        if model.route_view != Route::IrOnly {
            ui.checkbox(
                &mut model.hybrid.freeze_fdn,
                "Enable FDN Freeze in this hybrid route (stop new wet input)",
            );
        }
        if ui
            .add_enabled(
                snapshot.active && snapshot.freeze_request == 0 && !snapshot.pending,
                egui::Button::new("Apply live audition"),
            )
            .clicked()
        {
            apply_form(model);
        }
        if !model.hybrid.error.is_empty() {
            theme::error(ui, &model.hybrid.error);
        }
    });
}

/// The two hybrid knobs in the main macro row. Both are always shown; they
/// are dimmed only when they cannot act (IR not loaded, or serial routing).
///
/// * A/B fade: 0 % = A only, 100 % = B only, between = A + B (constant power).
/// * Conv mix: 0 % = FDN only, 100 % = IR only, between = Parallel (constant
///   power). In ER/Tail it balances the early IR against the late FDN.
///
/// `loaded` tells whether IR A / IR B currently have a usable asset.
pub(crate) fn macro_knobs(
    ui: &mut egui::Ui,
    form: &mut Form,
    route: &mut Route,
    loaded: [bool; 2],
    width: f32,
) {
    let fade_routing = matches!(
        form.ir_route,
        None | Some(IrRoute::AOnly | IrRoute::BOnly | IrRoute::Parallel)
    );
    let fade_enabled = fade_routing && loaded[0] && loaded[1];
    let fade_tip = if !fade_routing {
        "Serial A › B / B › A routing: choose A, B or A + B on the Convolution page to fade."
    } else if !fade_enabled {
        "Load IR A and IR B on the Convolution page to fade between them."
    } else {
        "0 % = IR A only, 100 % = IR B only; between plays both at constant power. Applied after the gesture."
    };
    let mut fade = ab_fade_percent(form);
    if Knob::new("A/B fade", &mut fade, Scale::linear(0.0, 100.0))
        .unit("%")
        .decimals(0)
        .enabled(fade_enabled)
        .tooltip(fade_tip)
        .width(width)
        .show(ui)
        .changed
    {
        set_ab_fade(form, fade);
    }

    let selected_loaded = match form.ir_route {
        Some(IrRoute::AOnly) => loaded[0],
        Some(IrRoute::BOnly) => loaded[1],
        Some(_) => loaded[0] && loaded[1],
        None => false,
    };
    let serial = matches!(*route, Route::IrThenFdn | Route::FdnThenIr);
    let mix_enabled = selected_loaded && !serial;
    let mix_tip = if serial {
        "IR › FDN / FDN › IR are serial: there is no FDN / IR balance. Choose another route on the Convolution page."
    } else if !mix_enabled {
        "Load the IR selected for A/B routing on the Convolution page."
    } else if *route == Route::ErTail {
        "Early IR against late FDN at constant power. Applied after the gesture."
    } else {
        "0 % = FDN only, 100 % = IR only; between runs both in parallel at constant power. Applied after the gesture."
    };
    let mut mix = conv_mix_percent(form, *route);
    if Knob::new("Conv mix", &mut mix, Scale::linear(0.0, 100.0))
        .unit("%")
        .decimals(0)
        .enabled(mix_enabled)
        .tooltip(mix_tip)
        .width(width)
        .show(ui)
        .changed
    {
        set_conv_mix(form, route, mix);
    }
}

fn linear(value: &str) -> f32 {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(1.0)
}

/// Constant-power position (0..=100 %) of `second` against `first`.
fn power_percent(first: &str, second: &str) -> f32 {
    let (a, b) = (linear(first), linear(second));
    if a == 0.0 && b == 0.0 {
        return 50.0;
    }
    (b.atan2(a) / std::f32::consts::FRAC_PI_2 * 100.0).clamp(0.0, 100.0)
}

/// Gains for a constant-power position; the inverse of [`power_percent`].
fn power_gains(percent: f32) -> [String; 2] {
    let angle = percent.clamp(0.0, 100.0) / 100.0 * std::f32::consts::FRAC_PI_2;
    [angle.cos().to_string(), angle.sin().to_string()]
}

pub(super) fn ab_fade_percent(form: &Form) -> f32 {
    match form.ir_route {
        None | Some(IrRoute::AOnly) => 0.0,
        Some(IrRoute::BOnly) => 100.0,
        Some(_) => power_percent(&form.slot_gain[0], &form.slot_gain[1]),
    }
}

/// Only the exact ends switch to a single IR, so a slow drag away from an end
/// keeps accumulating instead of snapping back.
pub(super) fn set_ab_fade(form: &mut Form, percent: f32) {
    if percent <= 0.0 {
        form.ir_route = Some(IrRoute::AOnly);
        form.slot_gain[0] = "1".into();
    } else if percent >= 100.0 {
        form.ir_route = Some(IrRoute::BOnly);
        form.slot_gain[1] = "1".into();
    } else {
        form.ir_route = Some(IrRoute::Parallel);
        form.slot_gain = power_gains(percent);
    }
}

pub(super) fn conv_mix_percent(form: &Form, route: Route) -> f32 {
    match route {
        Route::FdnOnly => 0.0,
        Route::IrOnly => 100.0,
        _ => power_percent(&form.fdn_gain, &form.ir_gain),
    }
}

pub(super) fn set_conv_mix(form: &mut Form, route: &mut Route, percent: f32) {
    if *route == Route::ErTail {
        [form.fdn_gain, form.ir_gain] = power_gains(percent);
    } else if percent <= 0.0 {
        *route = Route::FdnOnly;
    } else if percent >= 100.0 {
        *route = Route::IrOnly;
        form.ir_gain = "1".into();
    } else {
        *route = Route::Parallel;
        [form.fdn_gain, form.ir_gain] = power_gains(percent);
    }
}
