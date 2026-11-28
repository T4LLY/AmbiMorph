//! Hybrid audition and explicit embedded state controls. Final product
//! resource and alignment policies remain gated.
use crate::controllers::ir_jobs::IrJob;
use crate::editor::{EditorModel, Snapshot};
use crate::widgets::routing::Route;
mod view;
use reverb_hybrid::IrRoute;
use reverb_hybrid::alignment::{AlignmentSuggestion, suggest};
use reverb_hybrid::preview::{ErTailConfig, OuterRoute, PrepareLimits, PreviewConfig, PreviewSlot};
use reverb_ir::{Mapping, ResampleGain};
use std::sync::Arc;
pub(crate) use view::{draw_header, draw_settings, macro_knobs};

pub(crate) struct Form {
    auto_apply: bool,
    staged: Option<Arc<PreviewConfig>>,
    last_form: Option<Arc<PreviewConfig>>,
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

impl Default for Form {
    fn default() -> Self {
        Self {
            auto_apply: true,
            staged: None,
            last_form: None,
            ir_route: Some(IrRoute::AOnly),
            mapping: ["auto".into(), "auto".into()],
            slot_gain: ["1".into(), "1".into()],
            partitions: "16,64,256,1024,4096".into(),
            radius: "16".into(),
            area_gain: Some(true),
            buffer_bytes: "134217728".into(),
            fdn_gain: "1".into(),
            ir_gain: "1".into(),
            er_start: "0".into(),
            er_end: "80".into(),
            er_fade: "20".into(),
            tail_delay: "60".into(),
            retirement_fade: String::new(),
            retirement_hold: String::new(),
            live_buffer_bytes: "268435456".into(),
            embed_in_state: false,
            embedded_bytes: "1048576".into(),
            freeze_fdn: false,
            onset_db: "-30".into(),
            maximum_gain: "2".into(),
            alignment_job: None,
            alignment_result: None,
            error: String::new(),
        }
    }
}

fn automatic_mapping(channels: usize) -> Result<Mapping, String> {
    match channels {
        // The wet input already duplicates mono hosts; diagonal mapping also
        // keeps the right channel of a stereo host audible for a mono IR.
        1 => Ok(Mapping::Stereo { left: 0, right: 0 }),
        2 => Ok(Mapping::Stereo { left: 0, right: 1 }),
        4 => Ok(Mapping::TrueStereo {
            ll: 0,
            lr: 1,
            rl: 2,
            rr: 3,
        }),
        _ => Err("IR must contain 1, 2 or 4 channels".into()),
    }
}

/// Only explicitly completed WAV acquisitions select an audible route.
pub(crate) fn audition_loaded(model: &mut EditorModel, index: usize) {
    model.hybrid.mapping[index] = "auto".into();
    let was_fdn = model.route_view == Route::FdnOnly;
    if was_fdn {
        model.route_view = Route::IrOnly;
    }
    if was_fdn
        || matches!(
            model.hybrid.ir_route,
            None | Some(IrRoute::AOnly | IrRoute::BOnly)
        )
    {
        model.hybrid.ir_route = Some(if index == 0 {
            IrRoute::AOnly
        } else {
            IrRoute::BOnly
        });
    }
}

/// External state, preset, undo or rejection wins over local form values.
/// An acknowledged own submission must not discard the unused IR slot.
pub(crate) fn observe_draft(model: &mut EditorModel) {
    let draft = model.sync.draft.hybrid.clone();
    if draft == model.hybrid.staged {
        return;
    }
    if let Some(config) = &draft {
        restore_form(model, config);
    } else {
        model.route_view = Route::FdnOnly;
    }
    model.hybrid.staged = draft;
    model.hybrid.last_form = if model.route_view == Route::FdnOnly {
        None
    } else {
        build(model).ok().map(Arc::new)
    };
}

pub(crate) fn auto_apply(model: &mut EditorModel, snapshot: &Snapshot<'_>) {
    // Also runs when the user has left the page, so an asynchronous render
    // can finish without requiring the Convolution tab to remain open.
    if !model.hybrid.auto_apply
        || !snapshot.active
        || snapshot.pending
        || snapshot.freeze_request != 0
    {
        return;
    }
    stage_form(model, false);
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
            let asset = model
                .ir
                .hybrid_asset(i)
                .ok_or("Load or finish rendering the selected IR")?;
            let mapping = if f.mapping[i] == "auto" {
                automatic_mapping(asset.channels().len())?
            } else {
                mapping(&f.mapping[i])?
            };
            mapping
                .paths(&asset)
                .map_err(|e| format!("IR mapping: {e:?}"))?;
            *dst = Some(PreviewSlot {
                asset,
                mapping,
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

fn apply_form(model: &mut EditorModel) {
    stage_form(model, true);
}

fn stage_form(model: &mut EditorModel, explicit: bool) {
    let candidate = if model.route_view == Route::FdnOnly {
        None
    } else {
        match build(model) {
            Ok(config) => Some(Arc::new(config)),
            Err(error) => {
                model.hybrid.error = error;
                return;
            }
        }
    };
    model.hybrid.error.clear();
    if !explicit && candidate == model.hybrid.last_form {
        return;
    }
    model.hybrid.last_form = candidate.clone();
    if candidate != model.sync.draft.hybrid {
        model.sync.draft.hybrid = candidate.clone();
        model.hybrid.staged = candidate;
    }
    if explicit {
        model.sync.request_apply();
    }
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
            f.mapping[i] = "auto".into();
            f.slot_gain[i] = "1".into();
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
    f.fdn_gain = if config.route == OuterRoute::IrOnly {
        "1".into()
    } else {
        config.fdn_gain.to_string()
    };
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
mod tests;
