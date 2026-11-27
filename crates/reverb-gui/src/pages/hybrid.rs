//! Session-only audition controls. Product asset persistence and ER/Tail
//! remain gated by the existing OpenSpec approval requirements.
use crate::editor::{EditorModel, Snapshot, actions::Actions};
use crate::theme;
use crate::widgets::routing::{self, Route};
use reverb_hybrid::IrRoute;
use reverb_hybrid::preview::{OuterRoute, PrepareLimits, PreviewConfig, PreviewSlot};
use reverb_ir::{Mapping, ResampleGain};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Form {
    ir_route: Option<IrRoute>,
    mapping: [String; 2],
    slot_gain: [String; 2],
    partitions: String,
    radius: String,
    area_gain: Option<bool>,
    buffer_bytes: String,
    fdn_gain: String,
    ir_gain: String,
    error: String,
}

fn parse<T: std::str::FromStr>(value: &str, name: &str) -> Result<T, String> {
    value.trim().parse().map_err(|_| format!("Enter {name}"))
}

fn mapping(value: &str) -> Result<Mapping, String> {
    let (kind, values) = value.split_once(':').ok_or("Specify IR channel mapping")?;
    let indices: Vec<usize> = values
        .split(',')
        .map(|s| parse(s, "channel index"))
        .collect::<Result<_, _>>()?;
    match (kind.trim(), indices.as_slice()) {
        ("mono", [left, right]) => Ok(Mapping::MonoToStereo {
            left: *left,
            right: *right,
        }),
        ("stereo", [left, right]) => Ok(Mapping::Stereo {
            left: *left,
            right: *right,
        }),
        ("true", [ll, lr, rl, rr]) => Ok(Mapping::TrueStereo {
            ll: *ll,
            lr: *lr,
            rl: *rl,
            rr: *rr,
        }),
        _ => Err("Mapping: mono:L,R / stereo:L,R / true:LL,LR,RL,RR".into()),
    }
}

fn build(model: &EditorModel) -> Result<PreviewConfig, String> {
    let f = &model.hybrid;
    let route = match model.route_view {
        Route::IrOnly => OuterRoute::IrOnly,
        Route::Parallel => OuterRoute::Parallel,
        Route::IrThenFdn => OuterRoute::IrThenFdn,
        Route::FdnThenIr => OuterRoute::FdnThenIr,
        _ => return Err("Select an implemented IR route".into()),
    };
    let ir_route = f.ir_route.ok_or("Select IR A/B routing")?;
    let selected = match ir_route {
        IrRoute::AOnly => [true, false],
        IrRoute::BOnly => [false, true],
        _ => [true, true],
    };
    let mut slots = [None, None];
    for (i, dst) in slots.iter_mut().enumerate() {
        if selected[i] {
            *dst = Some(PreviewSlot {
                asset: model
                    .ir
                    .hybrid_asset(i)
                    .ok_or("Load/render the selected IR in the IR page first")?,
                mapping: mapping(&f.mapping[i])?,
                gain: parse(&f.slot_gain[i], "IR slot linear gain")?,
            });
        }
    }
    let limits = model.ir.limits.parse()?;
    let partitions = f
        .partitions
        .split(',')
        .map(|s| parse(s, "partition size"))
        .collect::<Result<_, _>>()?;
    Ok(PreviewConfig {
        route,
        ir_route,
        slots,
        partitions,
        resample_radius: parse(&f.radius, "SRC radius")?,
        resample_gain: match f.area_gain.ok_or("Select SRC gain policy")? {
            true => ResampleGain::ImpulseArea,
            false => ResampleGain::Waveform,
        },
        limits: PrepareLimits {
            max_ir_frames: limits.max_frames,
            max_buffer_bytes: parse(&f.buffer_bytes, "FFT buffer byte limit")?,
        },
        max_work: limits.max_work,
        fdn_gain: if route == OuterRoute::IrOnly {
            0.0
        } else {
            parse(&f.fdn_gain, "FDN linear gain")?
        },
        ir_gain: parse(&f.ir_gain, "IR linear gain")?,
    })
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

pub(crate) fn draw(
    ui: &mut egui::Ui,
    model: &mut EditorModel,
    snapshot: &Snapshot<'_>,
    actions: &mut Actions,
) {
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Hybrid routing / Live audition");
        ui.label(if snapshot.hybrid_active { "Last accepted graph: IR audition (session only)" } else { "Last accepted graph: Algorithmic / FDN only" });
        ui.label(snapshot.message);
        if snapshot.pending {
            ui.label("Preparing or transitioning graph…");
        }
        ui.horizontal_wrapped(|ui| {
            for route in Route::ALL {
                ui.selectable_value(&mut model.route_view, route, route.label());
            }
        });
        routing::show(ui, model.route_view, 220.0);
        theme::note(ui, model.route_view.structure());
        theme::note(ui, model.route_view.freeze());
        ui.label("Added convolution latency: 0 samples (existing direct-head FFT candidate)");
        if model.route_view == Route::ErTail {
            theme::note(ui, "ER/Tail is not enabled: crossover, timing and direct-sound policies need approval.");
        }
        if ui.add_enabled(snapshot.active && snapshot.freeze_request == 0, egui::Button::new("Return to FDN only")).clicked() {
            actions.hybrid = Some(None);
            model.hybrid.error.clear();
        }
    });
    if matches!(model.route_view, Route::FdnOnly | Route::ErTail) {
        return;
    }
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Audition settings");
        ui.horizontal_wrapped(|ui| {
            for (route, label) in [(IrRoute::AOnly,"A"),(IrRoute::BOnly,"B"),(IrRoute::Parallel,"A + B"),(IrRoute::AThenB,"A → B"),(IrRoute::BThenA,"B → A")] {
                ui.selectable_value(&mut model.hybrid.ir_route, Some(route), label);
            }
        });
        for i in 0..2 {
            ui.horizontal_wrapped(|ui| {
                let name = if i == 0 { "IR A" } else { "IR B" };
                let info = model.ir.hybrid_asset(i).map_or_else(|| "No current rendered asset".into(), |a| format!("{} ch / {} frames / {} Hz", a.channels().len(), a.frames(), a.sample_rate()));
                ui.label(format!("{name}: {info}"));
                field(ui, "Channel mapping", &mut model.hybrid.mapping[i], "stereo:0,1");
                field(ui, "Slot gain (linear)", &mut model.hybrid.slot_gain[i], "e.g. 1");
            });
        }
        theme::note(ui, "Zero-based indices: mono:0,0 (left input only), stereo:0,1 (diagonal), true:0,1,2,3 (LL, LR, RL, RR). Choose stereo mapping for stereo serial links.");
        model.ir.limits.show(ui);
        ui.horizontal_wrapped(|ui| {
            let f = &mut model.hybrid;
            field(ui, "FFT partitions", &mut f.partitions, "e.g. 16,64,256");
            field(ui, "SRC radius", &mut f.radius, "e.g. 16");
            field(ui, "FFT buffer bytes / graph", &mut f.buffer_bytes, "e.g. 8388608");
            if model.route_view != Route::IrOnly {
                field(ui, "FDN gain (linear)", &mut f.fdn_gain, "e.g. 0.5");
            }
            field(ui, "IR gain (linear)", &mut f.ir_gain, "e.g. 0.5");
        });
        ui.horizontal(|ui| {
            ui.label("SRC gain policy");
            ui.selectable_value(&mut model.hybrid.area_gain, Some(false), "Waveform");
            ui.selectable_value(&mut model.hybrid.area_gain, Some(true), "Impulse area");
        });
        theme::note(ui, "Explicit trial values only. Uses the completed IR snapshot, including any direct sound. Apply again after editing IR. No DAW or preset persistence; Freeze unavailable during hybrid audition. Old tail fades over existing graph transition; not full tail preservation.");
        if ui.add_enabled(snapshot.active && snapshot.freeze_request == 0 && !snapshot.pending, egui::Button::new("Apply live audition")).clicked() {
            match build(model) {
                Ok(config) => {
                    actions.hybrid = Some(Some(Arc::new(config)));
                    model.hybrid.error.clear();
                }
                Err(error) => model.hybrid.error = error,
            }
        }
        if !model.hybrid.error.is_empty() {
            ui.label(&model.hybrid.error);
        }
    });
}
