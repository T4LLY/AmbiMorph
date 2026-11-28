//! Ordered non-destructive edit steps and their mapping to waveform handles.
//!
//! Handles edit the leading `Trim` step and the `Envelope` (fade) step that
//! directly follows it, so their frame positions refer to the original IR.
use crate::theme;
use crate::widgets::Field;
use crate::widgets::waveform::Handles;
use reverb_ir::offline::{BandDecay, DecayAnalysis, Edit, PitchPreservingStretch, Stretch};

pub(crate) fn step_name(edit: &Edit) -> &'static str {
    match edit {
        Edit::Trim { .. } => "Trim",
        Edit::Reverse => "Reverse",
        Edit::Stretch(_) => "Stretch",
        Edit::PitchPreservingStretch(_) => "Pitch-preserving stretch",
        Edit::Envelope { .. } => "Fade",
        Edit::GainDb(_) => "Gain",
        Edit::NormalizePeak => "Normalize",
        Edit::BandGain { .. } => "Band gain",
        Edit::SpectralDecay { .. } => "Spectral decay",
    }
}

/// Editor starting values for a new step (explicit, editable, not defaults).
pub(crate) fn new_step(kind: &str, frames: usize) -> Option<Edit> {
    Some(match kind {
        "Trim" => Edit::Trim {
            start: 0,
            end: frames.max(1),
        },
        "Reverse" => Edit::Reverse,
        "Stretch" => Edit::Stretch(Stretch {
            ratio: 1.0,
            sinc_radius: 16,
        }),
        "Pitch-preserving stretch" => Edit::PitchPreservingStretch(PitchPreservingStretch {
            ratio: 1.0,
            window_ms: 40.0,
        }),
        "Fade" => Edit::Envelope {
            fade_in: 0,
            fade_out: 0,
        },
        "Gain" => Edit::GainDb(0.0),
        "Normalize" => Edit::NormalizePeak,
        "Band gain" => Edit::BandGain {
            edges_hz: vec![1000.0],
            gains: vec![1.0, 1.0],
        },
        "Spectral decay" => Edit::SpectralDecay {
            edges_hz: vec![1000.0],
            bands: vec![
                BandDecay {
                    target_seconds: 1.0,
                    max_gain: 1.0,
                };
                2
            ],
            analysis: DecayAnalysis {
                upper_db: -5.0,
                lower_db: -25.0,
                min_points: 64,
                min_r_squared: 0.9,
            },
        },
        _ => return None,
    })
}

pub(crate) const STEP_KINDS: [&str; 9] = [
    "Trim",
    "Reverse",
    "Stretch",
    "Pitch-preserving stretch",
    "Fade",
    "Gain",
    "Normalize",
    "Band gain",
    "Spectral decay",
];

/// Current handle positions for an original of `frames` frames.
pub(crate) fn handles(edits: &[Edit], frames: usize) -> Handles {
    let (trim_start, trim_end, index) = match edits.first() {
        Some(Edit::Trim { start, end }) => (*start, *end, 1),
        _ => (0, frames, 0),
    };
    let (fade_in, fade_out) = match edits.get(index) {
        Some(Edit::Envelope { fade_in, fade_out }) => (*fade_in, *fade_out),
        _ => (0, 0),
    };
    let mut h = Handles {
        trim_start,
        trim_end,
        fade_in,
        fade_out,
    };
    h.constrain(frames);
    h
}

/// Writes handle positions back, inserting the Trim/Fade steps if needed.
pub(crate) fn apply_handles(edits: &mut Vec<Edit>, h: Handles, frames: usize) {
    let trim = Edit::Trim {
        start: h.trim_start,
        end: h.trim_end,
    };
    if matches!(edits.first(), Some(Edit::Trim { .. })) {
        edits[0] = trim;
    } else if h.trim_start != 0 || h.trim_end != frames {
        edits.insert(0, trim);
    }
    let index = usize::from(matches!(edits.first(), Some(Edit::Trim { .. })));
    let fade = Edit::Envelope {
        fade_in: h.fade_in,
        fade_out: h.fade_out,
    };
    if matches!(edits.get(index), Some(Edit::Envelope { .. })) {
        edits[index] = fade;
    } else if h.fade_in != 0 || h.fade_out != 0 {
        edits.insert(index, fade);
    }
}

fn frames_field(ui: &mut egui::Ui, label: &str, value: &mut usize, rate: u32) -> bool {
    let changed = Field::new(label, value, 0..=usize::MAX >> 8)
        .unit("frames")
        .speed(10.0)
        .width(140.0)
        .show(ui)
        .changed();
    ui.label(format!(
        "{:.1} ms",
        *value as f64 * 1000.0 / f64::from(rate.max(1))
    ));
    changed
}

fn list_f64(
    ui: &mut egui::Ui,
    label: &str,
    values: &mut [f64],
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        for (i, v) in values.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                changed |= ui
                    .add(
                        egui::DragValue::new(v)
                            .range(range.clone())
                            .clamp_existing_to_range(false)
                            .speed(0.01)
                            .max_decimals(3)
                            .suffix(format!(" {unit}")),
                    )
                    .changed();
            });
        }
    });
    changed
}

/// Editor for one step's parameters. Returns true when it changed.
pub(crate) fn step_editor(ui: &mut egui::Ui, edit: &mut Edit, rate: u32) -> bool {
    let mut changed = false;
    match edit {
        Edit::Trim { start, end } => {
            ui.horizontal_wrapped(|ui| {
                changed |= frames_field(ui, "Start", start, rate);
                changed |= frames_field(ui, "End (exclusive)", end, rate);
            });
        }
        Edit::Reverse => theme::note(ui, "Reverses each channel in time."),
        Edit::Stretch(config) => {
            ui.horizontal_wrapped(|ui| {
                changed |= Field::new("Duration ratio", &mut config.ratio, 0.25..=4.0)
                    .unit("×")
                    .speed(0.005)
                    .decimals(3)
                    .show(ui)
                    .changed();
                changed |= Field::new("Sinc radius", &mut config.sinc_radius, 1..=64)
                    .speed(0.1)
                    .show(ui)
                    .changed();
            });
            theme::warning(ui, "Varispeed: changes pitch as well as duration.");
        }
        Edit::PitchPreservingStretch(config) => {
            ui.horizontal_wrapped(|ui| {
                changed |= Field::new("Duration ratio", &mut config.ratio, 0.25..=4.0)
                    .unit("×")
                    .speed(0.005)
                    .decimals(3)
                    .show(ui)
                    .changed();
                changed |= Field::new("Window", &mut config.window_ms, 10.0..=100.0)
                    .unit("ms")
                    .show(ui)
                    .changed();
            });
            theme::note(
                ui,
                "Offline WSOLA-style stretch; preserves local pitch, with shared channel alignment.",
            );
        }
        Edit::Envelope { fade_in, fade_out } => {
            ui.horizontal_wrapped(|ui| {
                changed |= frames_field(ui, "Fade in", fade_in, rate);
                changed |= frames_field(ui, "Fade out", fade_out, rate);
            });
            theme::note(ui, "Linear fades in frames of the stage they apply to.");
        }
        Edit::NormalizePeak => theme::note(
            ui,
            "Normalize the shared peak to 0 dBFS (preserves channel balance).",
        ),
        Edit::GainDb(db) => {
            changed |= Field::new("Gain", db, -60.0..=24.0)
                .unit("dB")
                .speed(0.05)
                .decimals(2)
                .default_value(Some(0.0))
                .show(ui)
                .changed();
        }
        Edit::BandGain { edges_hz, gains } => {
            changed |= band_edges(ui, edges_hz, gains, 1.0);
            changed |= list_f64(ui, "Gains", gains, 0.0..=4.0, "×");
            theme::note(
                ui,
                "Static per-band amplitude gains through the complementary filter bank.",
            );
        }
        Edit::SpectralDecay {
            edges_hz,
            bands,
            analysis,
        } => {
            let mut targets: Vec<f64> = bands.iter().map(|b| b.target_seconds).collect();
            let mut caps: Vec<f64> = bands.iter().map(|b| b.max_gain).collect();
            let mut edges = edges_hz.clone();
            let mut edge_changed = band_edges(ui, &mut edges, &mut targets, 1.0);
            caps.resize(targets.len(), 1.0);
            edge_changed |= list_f64(ui, "Target RT60", &mut targets, 0.01..=120.0, "s");
            edge_changed |= list_f64(ui, "Max gain", &mut caps, 1.0..=100.0, "×");
            if edge_changed {
                *edges_hz = edges;
                *bands = targets
                    .iter()
                    .zip(&caps)
                    .map(|(&target_seconds, &max_gain)| BandDecay {
                        target_seconds,
                        max_gain,
                    })
                    .collect();
                changed = true;
            }
            changed |= analysis_editor(ui, analysis);
            theme::note(
                ui,
                "Measured-to-target correction per band. Re-measure the result; exact RT60 is not guaranteed.",
            );
        }
    }
    changed
}

/// Band edge list editor keeping `values.len() == edges.len() + 1`.
fn band_edges(ui: &mut egui::Ui, edges: &mut Vec<f64>, values: &mut Vec<f64>, insert: f64) -> bool {
    let mut changed = list_f64(ui, "Band edges", edges, 20.0..=20_000.0, "Hz");
    ui.horizontal(|ui| {
        if ui
            .add_enabled(edges.len() < 8, egui::Button::new("+ Band").small())
            .clicked()
        {
            let next = edges.last().map_or(1000.0, |e| (e * 2.0).min(20_000.0));
            edges.push(next);
            values.push(insert);
            changed = true;
        }
        if ui
            .add_enabled(!edges.is_empty(), egui::Button::new("− Band").small())
            .clicked()
        {
            edges.pop();
            values.pop();
            changed = true;
        }
    });
    values.resize(edges.len() + 1, insert);
    changed
}

pub(crate) fn analysis_editor(ui: &mut egui::Ui, analysis: &mut DecayAnalysis) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        changed |= Field::new("Upper", &mut analysis.upper_db, -60.0..=-0.1)
            .unit("dB")
            .speed(0.1)
            .width(90.0)
            .show(ui)
            .changed();
        changed |= Field::new("Lower", &mut analysis.lower_db, -120.0..=-1.0)
            .unit("dB")
            .speed(0.1)
            .width(90.0)
            .show(ui)
            .changed();
        changed |= Field::new("Min points", &mut analysis.min_points, 2..=1_000_000)
            .speed(1.0)
            .width(90.0)
            .show(ui)
            .changed();
        changed |= Field::new("Min R²", &mut analysis.min_r_squared, 0.0..=1.0)
            .speed(0.001)
            .decimals(3)
            .width(90.0)
            .show(ui)
            .changed();
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_insert_and_update_leading_steps() {
        let mut edits = vec![Edit::Reverse];
        let h = handles(&edits, 1000);
        assert_eq!(
            (h.trim_start, h.trim_end, h.fade_in, h.fade_out),
            (0, 1000, 0, 0)
        );
        // Unchanged handles add nothing.
        apply_handles(&mut edits, h, 1000);
        assert_eq!(edits, vec![Edit::Reverse]);
        let moved = Handles {
            trim_start: 100,
            trim_end: 900,
            fade_in: 50,
            fade_out: 0,
        };
        apply_handles(&mut edits, moved, 1000);
        assert_eq!(
            edits,
            vec![
                Edit::Trim {
                    start: 100,
                    end: 900
                },
                Edit::Envelope {
                    fade_in: 50,
                    fade_out: 0
                },
                Edit::Reverse
            ]
        );
        assert_eq!(handles(&edits, 1000), moved);
        let again = Handles {
            trim_start: 0,
            ..moved
        };
        apply_handles(&mut edits, again, 1000);
        assert_eq!(edits.len(), 3, "existing steps are updated in place");
        assert_eq!(edits[0], Edit::Trim { start: 0, end: 900 });
    }

    #[test]
    fn every_step_kind_has_a_starting_value() {
        for kind in STEP_KINDS {
            let edit = new_step(kind, 480).unwrap();
            assert_eq!(step_name(&edit), kind);
        }
        assert!(new_step("Unknown", 1).is_none());
    }
}
