//! Type-specific module parameter panels. Editing ranges stay inside the
//! existing preparation checks (design.md §7); musical ranges are not
//! approved. Invalid combinations are still rejected by validation.
use super::texture_parameters;
use crate::theme;
use crate::widgets::{Field, Knob, Scale};
use reverb_effects::{Effect, FilterKind};

const COEFFICIENT: Scale = Scale::linear(-0.99, 0.99);

fn hz_scale(rate: f32, min: f32, max: f32) -> Scale {
    Scale::log(min, max.min(rate * 0.5 * 0.98))
}

pub(crate) fn draw(ui: &mut egui::Ui, effect: &mut Effect, rate: f32) {
    let max_samples = rate as usize;
    match effect {
        Effect::AllPass {
            samples,
            coefficient,
        } => {
            ui.horizontal_wrapped(|ui| {
                Field::new("Delay", samples, 1..=max_samples)
                    .unit("smp")
                    .speed(0.5)
                    .show(ui);
                Knob::new("Coefficient", coefficient, COEFFICIENT)
                    .decimals(3)
                    .show(ui);
            });
        }
        Effect::NestedAllPass {
            outer_samples,
            inner_samples,
            outer,
            inner,
        } => {
            ui.horizontal_wrapped(|ui| {
                Field::new("Outer delay", outer_samples, 1..=max_samples)
                    .unit("smp")
                    .speed(0.5)
                    .show(ui);
                Field::new("Inner delay", inner_samples, 1..=max_samples)
                    .unit("smp")
                    .speed(0.5)
                    .show(ui);
                Knob::new("Outer coef.", outer, COEFFICIENT)
                    .decimals(3)
                    .show(ui);
                Knob::new("Inner coef.", inner, COEFFICIENT)
                    .decimals(3)
                    .show(ui);
            });
        }
        Effect::Dispersion { sections } => {
            table(
                ui,
                "Sections (delay, coefficient)",
                sections,
                16,
                (7, 0.5),
                |ui, (d, a)| {
                    Field::new("Delay", d, 1..=max_samples)
                        .unit("smp")
                        .speed(0.5)
                        .width(100.0)
                        .show_inline(ui);
                    Field::new("Coef.", a, -0.99..=0.99)
                        .speed(0.005)
                        .decimals(3)
                        .width(80.0)
                        .show_inline(ui);
                },
            );
        }
        Effect::VelvetDiffusion { taps } => {
            table(
                ui,
                "Taps (delay, gain)",
                taps,
                128,
                (0, 0.0),
                |ui, (d, g)| {
                    Field::new("Delay", d, 0..=max_samples)
                        .unit("smp")
                        .speed(0.5)
                        .width(100.0)
                        .show_inline(ui);
                    Field::new("Gain", g, -1.0..=1.0)
                        .speed(0.005)
                        .decimals(3)
                        .width(80.0)
                        .show_inline(ui);
                },
            );
        }
        Effect::Filter { kind, hz, q, db } => {
            let has_gain = matches!(
                kind,
                FilterKind::LowShelf | FilterKind::HighShelf | FilterKind::Bell
            );
            ui.horizontal_wrapped(|ui| {
                Knob::new("Frequency", hz, hz_scale(rate, 10.0, 20_000.0))
                    .unit("Hz")
                    .decimals(0)
                    .show(ui);
                Knob::new("Q", q, Scale::log(0.1, 20.0))
                    .decimals(2)
                    .show(ui);
                if has_gain {
                    Knob::new("Gain", db, Scale::linear(-24.0, 24.0))
                        .unit("dB")
                        .decimals(1)
                        .default_value(Some(0.0))
                        .show(ui);
                }
            });
        }
        Effect::Formant {
            first_hz,
            second_hz,
            q,
        } => {
            ui.horizontal_wrapped(|ui| {
                Knob::new("First", first_hz, hz_scale(rate, 50.0, 8000.0))
                    .unit("Hz")
                    .decimals(0)
                    .show(ui);
                Knob::new("Second", second_hz, hz_scale(rate, 50.0, 8000.0))
                    .unit("Hz")
                    .decimals(0)
                    .show(ui);
                Knob::new("Q", q, Scale::log(0.5, 20.0))
                    .decimals(2)
                    .show(ui);
            });
        }
        Effect::Phaser {
            stages,
            center,
            depth,
            hz,
        } => {
            ui.horizontal_wrapped(|ui| {
                Field::new("Stages", stages, 1..=16)
                    .speed(0.05)
                    .width(80.0)
                    .show(ui);
                Knob::new("Center", center, Scale::linear(-0.95, 0.95))
                    .decimals(3)
                    .show(ui);
                Knob::new("Depth", depth, Scale::linear(0.0, 0.95))
                    .decimals(3)
                    .tooltip("|center| + depth must stay below 1")
                    .show(ui);
                Knob::new("Rate", hz, Scale::log(0.01, 20.0))
                    .unit("Hz")
                    .decimals(2)
                    .show(ui);
            });
            if center.abs() + *depth >= 1.0 {
                theme::warning(
                    ui,
                    "|center| + depth must be below 1; this setting will be rejected",
                );
            }
        }
        Effect::DelayModulation {
            base_samples,
            depth_samples,
            hz,
        } => {
            ui.horizontal_wrapped(|ui| {
                Knob::new("Base delay", base_samples, Scale::log(1.0, 2000.0))
                    .unit("smp")
                    .decimals(1)
                    .show(ui);
                Knob::new("Depth", depth_samples, Scale::linear(0.0, 1000.0))
                    .unit("smp")
                    .decimals(1)
                    .tooltip("base − depth must stay ≥ 1 sample")
                    .show(ui);
                Knob::new("Rate", hz, Scale::log(0.01, 2000.0))
                    .unit("Hz")
                    .decimals(2)
                    .show(ui);
            });
            if *base_samples - *depth_samples < 1.0 {
                theme::warning(
                    ui,
                    "Base − depth is below 1 sample; this setting will be rejected",
                );
            }
        }
        Effect::FrequencyShift { half_taps, hz } => {
            ui.horizontal_wrapped(|ui| {
                Field::new("Half taps", half_taps, 2..=256)
                    .speed(0.2)
                    .width(90.0)
                    .tooltip("Hilbert filter half length; adds latency")
                    .show(ui);
                Knob::new("Shift", hz, Scale::linear(-2000.0, 2000.0))
                    .unit("Hz")
                    .decimals(1)
                    .default_value(Some(0.0))
                    .show(ui);
            });
        }
        Effect::RingModulation { hz } => {
            Knob::new("Rate", hz, hz_scale(rate, 0.1, 5000.0))
                .unit("Hz")
                .decimals(1)
                .show(ui);
        }
        Effect::Saturation { drive } => {
            Knob::new("Drive", drive, Scale::linear(0.0, 10.0))
                .decimals(2)
                .show(ui);
        }
        Effect::EnvelopeGate { threshold, release } => {
            ui.horizontal_wrapped(|ui| {
                Knob::new("Threshold", threshold, Scale::linear(0.0, 0.5))
                    .decimals(4)
                    .show(ui);
                Knob::new("Release", release, Scale::linear(0.0, 0.9999))
                    .decimals(4)
                    .tooltip("Per-sample release coefficient (< 1)")
                    .show(ui);
            });
        }
        Effect::Texture(texture) => texture_parameters::draw(ui, texture),
        Effect::PitchShift { block, ratio } => {
            texture_parameters::block_size(ui, block, 16);
            Knob::new("Ratio", ratio, Scale::log(0.25, 4.0)).show(ui);
        }
        Effect::Granular {
            block,
            grain,
            ratio,
        } => {
            texture_parameters::block_size(ui, block, 16);
            *grain = (*grain).min(*block);
            Field::new("Grain", grain, 2..=*block).unit("smp").show(ui);
            Knob::new("Ratio", ratio, Scale::log(0.25, 4.0)).show(ui);
        }
        Effect::Reverse { block } => texture_parameters::block_size(ui, block, 16),
        Effect::SpectralShift { block, bins } => {
            texture_parameters::block_size(ui, block, 16);
            let limit = (*block / 2) as i32;
            *bins = (*bins).clamp(-limit, limit);
            Field::new("Shift", bins, -limit..=limit)
                .unit("bins")
                .show(ui);
        }
        Effect::SpectralBlur { block, radius } => {
            texture_parameters::block_size(ui, block, 16);
            *radius = (*radius).min(*block / 2 - 1);
            Field::new("Radius", radius, 1..=(*block / 2 - 1))
                .unit("bins")
                .show(ui);
        }
        Effect::HarmonicResonance {
            block,
            fundamental,
            amount,
        } => {
            texture_parameters::block_size(ui, block, 16);
            let min = rate / *block as f32;
            *fundamental = (*fundamental).clamp(min, rate * 0.49);
            Knob::new("Fundamental", fundamental, Scale::log(min, rate * 0.49))
                .unit("Hz")
                .show(ui);
            Knob::new("Amount", amount, Scale::linear(0.0, 1.0)).show(ui);
        }
    }
}

/// Editable list of pairs with add/remove, bounded by `max`, at least one row.
fn table<A, B>(
    ui: &mut egui::Ui,
    title: &str,
    rows: &mut Vec<(A, B)>,
    max: usize,
    insert: (A, B),
    mut row: impl FnMut(&mut egui::Ui, (&mut A, &mut B)),
) {
    theme::note(ui, title);
    let mut remove = None;
    let count = rows.len();
    for (i, (a, b)) in rows.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{:>2}", i + 1));
                row(ui, (a, b));
                if ui
                    .add_enabled(count > 1, egui::Button::new("✖").small())
                    .on_hover_text("Remove row")
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
    }
    if ui
        .add_enabled(rows.len() < max, egui::Button::new("+ Add row"))
        .on_disabled_hover_text(format!("At most {max} rows"))
        .clicked()
    {
        rows.push(insert);
    }
}
