//! Hybrid audition and explicit embedded state controls. Final product
//! resource and alignment policies remain gated.
use crate::controllers::ir_jobs::IrJob;
use crate::editor::{EditorModel, Snapshot};
use crate::theme;
use crate::widgets::routing::{self, Route};
use reverb_hybrid::IrRoute;
use reverb_hybrid::alignment::{AlignmentSuggestion, suggest};
use reverb_hybrid::preview::{ErTailConfig, OuterRoute, PrepareLimits, PreviewConfig, PreviewSlot};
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
    er_start: String,
    er_end: String,
    er_fade: String,
    tail_delay: String,
    retirement_fade: String,
    retirement_hold: String,
    live_buffer_bytes: String,
    embed_in_state: bool,
    embedded_bytes: String,
    freeze_fdn: bool,
    onset_db: String,
    maximum_gain: String,
    alignment_job: Option<IrJob<AlignmentSuggestion>>,
    alignment_result: Option<AlignmentSuggestion>,
    error: String,
}

fn parse<T: std::str::FromStr>(value: &str, name: &str) -> Result<T, String> {
    value.trim().parse().map_err(|_| format!("Enter {name}"))
}

fn optional<T: std::str::FromStr>(value: &str, name: &str) -> Result<Option<T>, String> {
    if value.trim().is_empty() {
        Ok(None)
    } else {
        parse(value, name).map(Some)
    }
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
        Route::ErTail => OuterRoute::ErTail(ErTailConfig {
            start_ms: parse(&f.er_start, "ER start (ms)")?,
            end_ms: parse(&f.er_end, "ER end (ms)")?,
            fade_ms: parse(&f.er_fade, "ER fade (ms)")?,
            tail_delay_ms: parse(&f.tail_delay, "FDN input delay (ms)")?,
        }),
        Route::FdnOnly => return Err("Select an IR route".into()),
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
                source: model.ir.hybrid_source(i),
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
        retirement_fade_ms: if f.retirement_fade.trim().is_empty() {
            None
        } else {
            Some(parse(&f.retirement_fade, "retirement fade (ms)")?)
        },
        embed_in_state: f.embed_in_state,
        max_embedded_bytes: optional(&f.embedded_bytes, "embedded decoded IR bytes")?,
        freeze_fdn: f.freeze_fdn && route != OuterRoute::IrOnly,
        max_live_buffer_bytes: optional(&f.live_buffer_bytes, "live router buffer bytes")?,
        retirement_hold_ms: optional(&f.retirement_hold, "retirement hold (ms)")?,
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

fn apply_form(model: &mut EditorModel) {
    if model.route_view == Route::FdnOnly {
        model.sync.draft.hybrid = None;
        model.hybrid.error.clear();
        model.sync.request_apply();
        return;
    }
    match build(model) {
        Ok(config) => {
            model.sync.draft.hybrid = Some(Arc::new(config));
            model.hybrid.error.clear();
            model.sync.request_apply();
        }
        Err(error) => model.hybrid.error = error,
    }
}

pub(crate) fn draw(ui: &mut egui::Ui, model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    if let Some(result) = model.hybrid.alignment_job.as_ref().and_then(IrJob::poll) {
        model.hybrid.alignment_job = None;
        match result {
            Ok(result) => model.hybrid.alignment_result = Some(result),
            Err(error) => model.hybrid.error = error,
        }
    }
    theme::card().show(ui, |ui| {
        theme::heading(ui, "Hybrid routing / Live audition");
        ui.label(if snapshot.hybrid_active { "Last accepted graph: Hybrid" } else { "Last accepted graph: Algorithmic / FDN only" });
        if let Some(saved) = snapshot.settings.hybrid.as_ref() {
            ui.label(if saved.embed_in_state { "Requested state: embedded IR" } else { "Requested state: session only" });
            if ui.add_enabled(!model.ir.busy() && !snapshot.pending, egui::Button::new("Restore saved A/B and routing to editor (replaces drafts)")).clicked() {
                restore_form(model, saved);
            }
        }
        ui.label(snapshot.message);
        if snapshot.pending {
            ui.label("Preparing or transitioning graph…");
        }
        ui.horizontal_wrapped(|ui| {
            for route in Route::ALL {
                ui.selectable_value(&mut model.route_view, route, route.label());
            }
        });
        theme::note(ui, "Route and IR controls below are a draft until Apply live audition. General settings auto apply; this form requires explicit confirmation.");
        if ui.add_enabled(snapshot.active && snapshot.freeze_request == 0 && !snapshot.pending, egui::Button::new("Apply live audition")).on_disabled_hover_text("Activate audio, release Freeze and let the pending transition finish first").clicked() {
            apply_form(model);
        }
        if !model.hybrid.error.is_empty() {
            theme::error(ui, &model.hybrid.error);
        }
        routing::show(ui, model.route_view, 220.0);
        theme::note(ui, model.route_view.structure());
        theme::note(ui, model.route_view.freeze());
        ui.label("Added convolution latency: 0 samples (existing direct-head FFT candidate)");
        if model.route_view == Route::ErTail {
            theme::note(ui, "Manual ER/Tail trial: edit early IR window and FDN input delay; use Main/Decay for late tonal balance. Built-in FDN early reflections are skipped.");
        }
        if ui.add_enabled(snapshot.active && snapshot.freeze_request == 0, egui::Button::new("Return to FDN only")).clicked() {
            model.route_view = Route::FdnOnly;
            apply_form(model);
        }
    });
    if model.route_view == Route::FdnOnly {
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
        if model.route_view == Route::ErTail {
            ui.horizontal_wrapped(|ui| {
                let f = &mut model.hybrid;
                field(ui, "ER start (ms)", &mut f.er_start, "0 = retain direct");
                field(ui, "ER end (ms)", &mut f.er_end, "exclusive end");
                field(ui, "ER fade (ms)", &mut f.er_fade, "positive duration");
                field(ui, "FDN input delay (ms)", &mut f.tail_delay, "0 = no delay");
            });
            theme::note(ui, "A, B or A+B only. Start silences earlier taps without moving later taps; fade ends at ER end. FDN's own delay follows the added input delay. Automatic estimate is time/level only; match spectral decay separately.");
            ui.horizontal_wrapped(|ui| {
                field(ui, "Onset threshold (dB)", &mut model.hybrid.onset_db, "negative dB");
                field(ui, "Maximum FDN gain", &mut model.hybrid.maximum_gain, "positive linear gain");
                if ui.add_enabled(model.hybrid.alignment_job.is_none(), egui::Button::new("Measure ER/Tail alignment")).clicked() {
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
                    if ui.button("Cancel probe").clicked() { job.cancel(); }
                }
                if let Some(result) = model.hybrid.alignment_result {
                    ui.label(format!("Measured snapshot: {} ms / {:.3} gain", result.tail_delay_ms, result.fdn_gain));
                    if ui.button("Use estimate").clicked() {
                        model.hybrid.tail_delay = result.tail_delay_ms.to_string();
                        model.hybrid.fdn_gain = result.fdn_gain.to_string();
                        model.hybrid.alignment_result = None;
                    }
                }
            });
        }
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
            field(ui, "Retirement fade (ms)", &mut f.retirement_fade, "blank = host fade");
            field(ui, "Retirement hold (ms)", &mut f.retirement_hold, "blank = no hold");
            field(ui, "Live router bytes", &mut f.live_buffer_bytes, "blank = per graph only");
        });
        ui.horizontal(|ui| {
            ui.label("SRC gain policy");
            ui.selectable_value(&mut model.hybrid.area_gain, Some(false), "Waveform");
            ui.selectable_value(&mut model.hybrid.area_gain, Some(true), "Impulse area");
        });
        ui.checkbox(&mut model.hybrid.embed_in_state, "Embed IR samples and edit recipe in DAW / presets");
        if model.hybrid.embed_in_state {
            field(ui, "Decoded embedded IR bytes", &mut model.hybrid.embedded_bytes, "explicit byte limit");
            theme::note(ui, "Decoded sample limit (original + edited); JSON may be much larger. Preset files retain the 4 MiB limit.");
        }
        if model.route_view != Route::IrOnly {
            ui.checkbox(&mut model.hybrid.freeze_fdn, "Enable FDN Freeze in this hybrid route (stop new wet input)");
        }
        theme::note(ui, "Embedding is opt-in; only embed material you may save/share. IR-only cannot Freeze. FDN → IR continues filtering the held FDN. Hold keeps the retiring output at unity before fading; overlap may increase level and CPU. Live router bytes covers active + retiring DSP buffers, not whole-process memory. Apply again after editing IR.");
        if ui.add_enabled(snapshot.active && snapshot.freeze_request == 0 && !snapshot.pending, egui::Button::new("Apply live audition")).clicked() {
            apply_form(model);
        }
        if !model.hybrid.error.is_empty() {
            ui.label(&model.hybrid.error);
        }
    });
}

fn start_alignment(
    model: &EditorModel,
    spec: reverb_core::audio::PrepareSpec,
) -> Result<IrJob<AlignmentSuggestion>, String> {
    let config = build(model)?;
    let limits = model.ir.limits.parse()?;
    let onset = parse(&model.hybrid.onset_db, "onset threshold")?;
    let gain = parse(&model.hybrid.maximum_gain, "maximum gain")?;
    let mut settings = model.sync.draft.clone();
    settings.pre_delay_ms = 0.0;
    settings.input_gain_db = 0.0;
    settings.chains.pre = None;
    settings.chains.post = None;
    settings.chains.parallel = None;
    IrJob::spawn("ER/Tail alignment", limits, move |job| {
        suggest(
            spec,
            &config,
            || settings.prepare_algorithmic(spec),
            onset,
            gain,
            job,
        )
    })
}

fn restore_form(model: &mut EditorModel, config: &PreviewConfig) {
    model.route_view = match config.route {
        OuterRoute::IrOnly => Route::IrOnly,
        OuterRoute::Parallel => Route::Parallel,
        OuterRoute::IrThenFdn => Route::IrThenFdn,
        OuterRoute::FdnThenIr => Route::FdnThenIr,
        OuterRoute::ErTail(_) => Route::ErTail,
    };
    model.ir.restore_hybrid(config);
    model.ir.limits.frames = config.limits.max_ir_frames.to_string();
    model.ir.limits.work = config.max_work.to_string();
    let f = &mut model.hybrid;
    f.ir_route = Some(config.ir_route);
    for (i, slot) in config.slots.iter().enumerate() {
        if let Some(slot) = slot {
            f.mapping[i] = match slot.mapping {
                Mapping::MonoToStereo { left, right } => format!("mono:{left},{right}"),
                Mapping::Stereo { left, right } => format!("stereo:{left},{right}"),
                Mapping::TrueStereo { ll, lr, rl, rr } => format!("true:{ll},{lr},{rl},{rr}"),
            };
            f.slot_gain[i] = slot.gain.to_string();
        } else {
            f.mapping[i].clear();
            f.slot_gain[i].clear();
        }
    }
    f.partitions = config
        .partitions
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    f.radius = config.resample_radius.to_string();
    f.area_gain = Some(config.resample_gain == ResampleGain::ImpulseArea);
    f.buffer_bytes = config.limits.max_buffer_bytes.to_string();
    f.fdn_gain = config.fdn_gain.to_string();
    f.ir_gain = config.ir_gain.to_string();
    f.retirement_fade = config
        .retirement_fade_ms
        .map_or_else(String::new, |v| v.to_string());
    f.retirement_hold = config
        .retirement_hold_ms
        .map_or_else(String::new, |v| v.to_string());
    f.live_buffer_bytes = config
        .max_live_buffer_bytes
        .map_or_else(String::new, |v| v.to_string());
    f.embed_in_state = config.embed_in_state;
    f.embedded_bytes = config
        .max_embedded_bytes
        .map_or_else(String::new, |v| v.to_string());
    f.freeze_fdn = config.freeze_fdn;
    if let OuterRoute::ErTail(er) = config.route {
        f.er_start = er.start_ms.to_string();
        f.er_end = er.end_ms.to_string();
        f.er_fade = er.fade_ms.to_string();
        f.tail_delay = er.tail_delay_ms.to_string();
    }
    f.error.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::{BusLayout, PrepareSpec};
    use reverb_engine::{Reverb, handoff::ownership_channel, live::LiveEdit};
    use reverb_ir::IrAsset;

    #[test]
    fn applying_hybrid_form_gain_changes_live_audio_and_fdn_route_clears_it() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let mut model = EditorModel::with_config_dir(None);
        let config = PreviewConfig {
            route: OuterRoute::IrOnly,
            ir_route: IrRoute::AOnly,
            slots: [
                Some(PreviewSlot {
                    asset: Arc::new(
                        IrAsset::from_channels(48_000, vec![vec![1.0], vec![1.0]], 1).unwrap(),
                    ),
                    mapping: Mapping::Stereo { left: 0, right: 1 },
                    gain: 1.0,
                    source: None,
                }),
                None,
            ],
            partitions: vec![8, 32],
            resample_radius: 8,
            resample_gain: ResampleGain::Waveform,
            limits: PrepareLimits {
                max_ir_frames: 4096,
                max_buffer_bytes: 1024 * 1024,
            },
            max_work: 100_000,
            fdn_gain: 0.0,
            ir_gain: 1.0,
            retirement_fade_ms: None,
            embed_in_state: false,
            max_embedded_bytes: None,
            freeze_fdn: false,
            max_live_buffer_bytes: None,
            retirement_hold_ms: None,
        };
        model.sync.draft.mix = 100.0;
        restore_form(&mut model, &config);
        apply_form(&mut model);
        assert!(model.hybrid.error.is_empty());
        let previous = model.sync.draft.clone();
        let mut engine =
            Reverb::from_prepared(spec, previous.prepare(spec).unwrap(), previous.mix).unwrap();
        assert!((engine.process_frame(0.25, 0.25)[0] - 0.25).abs() < 1e-6);
        model.hybrid.ir_gain = "0.5".into();
        apply_form(&mut model);
        let next = model.sync.draft.clone();
        assert_eq!(next.hybrid.as_ref().unwrap().ir_gain, 0.5);
        let (mut control, mut audio) = ownership_channel();
        let mut live = LiveEdit::default();
        control.submit_latest(next.prepare_update(&previous, spec).unwrap());
        assert!(live.service(&mut engine, &mut audio, 48, true));
        for _ in 0..48 {
            engine.process_frame(0.0, 0.0);
        }
        live.service(&mut engine, &mut audio, 48, true);
        assert!(control.reclaim().unwrap().applied);
        assert!((engine.process_frame(0.25, 0.25)[0] - 0.125).abs() < 1e-6);
        model.route_view = Route::FdnOnly;
        apply_form(&mut model);
        assert!(model.sync.draft.hybrid.is_none());
    }
}
