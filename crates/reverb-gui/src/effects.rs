use reverb_core::module::ModuleDefinition;
use reverb_effects::{Effect, FilterKind};
use reverb_engine::chains::{ChainDefinition, EffectSlot};
use reverb_parameters::{MAX_CHAINS, MAX_MODULES_PER_CHAIN};
use reverb_presets::Settings;

fn trial_effects() -> Vec<Effect> {
    let mut effects = vec![
        Effect::AllPass {
            samples: 23,
            coefficient: 0.6,
        },
        Effect::NestedAllPass {
            outer_samples: 29,
            inner_samples: 13,
            outer: 0.55,
            inner: -0.3,
        },
        Effect::Dispersion {
            sections: vec![(7, 0.5), (19, -0.4)],
        },
        Effect::VelvetDiffusion {
            taps: vec![(0, 0.4), (13, -0.4), (31, 0.3)],
        },
        Effect::Formant {
            first_hz: 550.0,
            second_hz: 1200.0,
            q: 3.0,
        },
        Effect::Phaser {
            stages: 4,
            center: 0.4,
            depth: 0.3,
            hz: 2.0,
        },
        Effect::DelayModulation {
            base_samples: 30.0,
            depth_samples: 10.0,
            hz: 200.0,
        },
        Effect::FrequencyShift {
            half_taps: 24,
            hz: 50.0,
        },
        Effect::RingModulation { hz: 30.0 },
        Effect::Saturation { drive: 1.5 },
        Effect::EnvelopeGate {
            threshold: 0.01,
            release: 0.99,
        },
    ];
    for kind in [
        FilterKind::LowPass,
        FilterKind::HighPass,
        FilterKind::LowShelf,
        FilterKind::HighShelf,
        FilterKind::Bell,
        FilterKind::Notch,
        FilterKind::Resonator,
    ] {
        effects.push(Effect::Filter {
            kind,
            hz: 1300.0,
            q: 1.4,
            db: 0.0,
        });
    }
    effects
}

fn drag<T: egui::emath::Numeric>(ui: &mut egui::Ui, label: &str, value: &mut T) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.01));
    });
}
fn effect_parameters(ui: &mut egui::Ui, effect: &mut Effect) {
    match effect {
        Effect::AllPass {
            samples,
            coefficient,
        } => {
            drag(ui, "Samples", samples);
            drag(ui, "Coefficient", coefficient);
        }
        Effect::NestedAllPass {
            outer_samples,
            inner_samples,
            outer,
            inner,
        } => {
            drag(ui, "Outer samples", outer_samples);
            drag(ui, "Inner samples", inner_samples);
            drag(ui, "Outer coefficient", outer);
            drag(ui, "Inner coefficient", inner);
        }
        Effect::Dispersion { sections } => {
            for (i, (samples, coefficient)) in sections.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    drag(ui, "Samples", samples);
                    drag(ui, "Coefficient", coefficient);
                });
            }
            if ui
                .add_enabled(sections.len() < 16, egui::Button::new("Add section"))
                .clicked()
            {
                sections.push((7, 0.5));
            }
            if ui.button("Remove last section").clicked() {
                sections.pop();
            }
        }
        Effect::VelvetDiffusion { taps } => {
            for (i, (samples, gain)) in taps.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    drag(ui, "Samples", samples);
                    drag(ui, "Gain", gain);
                });
            }
            if ui
                .add_enabled(taps.len() < 128, egui::Button::new("Add tap"))
                .clicked()
            {
                taps.push((0, 0.0));
            }
            if ui.button("Remove last tap").clicked() {
                taps.pop();
            }
        }
        Effect::Filter { hz, q, db, .. } => {
            drag(ui, "Frequency Hz", hz);
            drag(ui, "Q", q);
            drag(ui, "Gain dB", db);
        }
        Effect::Formant {
            first_hz,
            second_hz,
            q,
        } => {
            drag(ui, "First Hz", first_hz);
            drag(ui, "Second Hz", second_hz);
            drag(ui, "Q", q);
        }
        Effect::Phaser {
            stages,
            center,
            depth,
            hz,
        } => {
            drag(ui, "Stages", stages);
            drag(ui, "Center", center);
            drag(ui, "Depth", depth);
            drag(ui, "Rate Hz", hz);
        }
        Effect::DelayModulation {
            base_samples,
            depth_samples,
            hz,
        } => {
            drag(ui, "Base samples", base_samples);
            drag(ui, "Depth samples", depth_samples);
            drag(ui, "Rate Hz", hz);
        }
        Effect::FrequencyShift { half_taps, hz } => {
            drag(ui, "Half taps", half_taps);
            drag(ui, "Shift Hz", hz);
        }
        Effect::RingModulation { hz } => drag(ui, "Rate Hz", hz),
        Effect::Saturation { drive } => drag(ui, "Drive", drive),
        Effect::EnvelopeGate { threshold, release } => {
            drag(ui, "Threshold", threshold);
            drag(ui, "Release coefficient", release);
        }
        _ => {
            ui.label("High-cost experimental FX are not yet enabled.");
        }
    }
}

pub(crate) fn draw(
    ui: &mut egui::Ui,
    settings: &mut Settings,
    selected: &mut usize,
    module: &mut usize,
) {
    let chains = &mut settings.chains;
    ui.label("Trial FX parameters; edits are validated before application. Shared definitions use independent per-line DSP state.");
    if ui
        .add_enabled(
            chains.definitions.len() < MAX_CHAINS,
            egui::Button::new("Add chain"),
        )
        .clicked()
    {
        chains.definitions.push(ChainDefinition {
            modules: Vec::new(),
            mix: 1.0,
            bypass: false,
        });
        *selected = chains.definitions.len() - 1;
    }
    if !chains.definitions.is_empty() {
        *selected = (*selected).min(chains.definitions.len() - 1);
        egui::ComboBox::from_id_salt("chain_select")
            .selected_text(format!("Chain {}", *selected + 1))
            .show_ui(ui, |ui| {
                for i in 0..chains.definitions.len() {
                    ui.selectable_value(selected, i, format!("Chain {}", i + 1));
                }
            });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    chains.definitions.len() < MAX_CHAINS,
                    egui::Button::new("Duplicate chain"),
                )
                .clicked()
            {
                chains
                    .definitions
                    .push(chains.definitions[*selected].clone());
                *selected = chains.definitions.len() - 1;
            }
            if ui.button("Delete chain").clicked() {
                chains.definitions.remove(*selected);
                for assignment in &mut chains.lines {
                    *assignment = assignment.and_then(|i| {
                        if i == *selected {
                            None
                        } else {
                            Some(i - usize::from(i > *selected))
                        }
                    });
                }
                *selected = (*selected).min(chains.definitions.len().saturating_sub(1));
            }
        });
        if let Some(chain) = chains.definitions.get_mut(*selected) {
            ui.checkbox(&mut chain.bypass, "Chain bypass");
            ui.add(egui::Slider::new(&mut chain.mix, 0.0..=1.0).text("Chain mix"));
            ui.menu_button("Add lightweight FX", |ui| {
                for effect in trial_effects() {
                    if ui
                        .add_enabled(
                            chain.modules.len() < MAX_MODULES_PER_CHAIN,
                            egui::Button::new(effect.id()),
                        )
                        .clicked()
                    {
                        chain.modules.push(EffectSlot {
                            effect,
                            mix: 1.0,
                            bypass: false,
                        });
                        *module = chain.modules.len() - 1;
                    }
                }
            });
            let mut remove = None;
            let mut swap = None;
            let count = chain.modules.len();
            for (i, slot) in chain.modules.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(module, i, slot.effect.id());
                        ui.checkbox(&mut slot.bypass, "Bypass");
                        if ui.add_enabled(i > 0, egui::Button::new("Up")).clicked() {
                            swap = Some((i, i - 1));
                        }
                        if ui
                            .add_enabled(i + 1 < count, egui::Button::new("Down"))
                            .clicked()
                        {
                            swap = Some((i, i + 1));
                        }
                        if ui.button("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                    if *module == i {
                        ui.add(egui::Slider::new(&mut slot.mix, 0.0..=1.0).text("Module mix"));
                        effect_parameters(ui, &mut slot.effect);
                    }
                });
            }
            if let Some(i) = remove {
                chain.modules.remove(i);
                *module = (*module).min(chain.modules.len().saturating_sub(1));
            } else if let Some((a, b)) = swap {
                chain.modules.swap(a, b);
                *module = b;
            }
        }
    }
    ui.separator();
    ui.heading("Line assignments");
    for i in 0..settings.network.lines.count() {
        ui.horizontal(|ui| {
            ui.label(format!("Line {}", i + 1));
            egui::ComboBox::from_id_salt(("assignment", i))
                .selected_text(
                    chains.lines[i].map_or_else(|| "No FX".into(), |c| format!("Chain {}", c + 1)),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chains.lines[i], None, "No FX");
                    for j in 0..chains.definitions.len() {
                        ui.selectable_value(
                            &mut chains.lines[i],
                            Some(j),
                            format!("Chain {}", j + 1),
                        );
                    }
                });
        });
    }
    ui.label("Pitch Shift / Granular / Reverse / Spectral Shift / Spectral Blur / Harmonic Resonance: pending audio quality and performance verification.");
}
