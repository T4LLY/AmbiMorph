//! Group Mix and Shape controls for the selected chain. No duplicate
//! persistent macro state: values are derived from the actual effect slots.
use super::macro_shape;
use crate::widgets::{Knob, Scale};
use reverb_core::module::ModuleDefinition;
use reverb_engine::chains::ChainDefinition;

const GROUPS: &[(&str, &[&str])] = &[
    ("Cloud", &["cloud_diffuser", "cross_diffusion"]),
    ("Bloom", &["bloom", "dual_tank", "dynamic_swell"]),
    (
        "Motion",
        &[
            "organic_modulation",
            "spatial_drift",
            "slow_frequency_drift",
        ],
    ),
    ("Softness", &["dark_velvet", "transient_softener"]),
    (
        "Mist",
        &[
            "spectral_mist",
            "granular_cloud",
            "reverse_cloud",
            "temporal_stretch",
            "infinite_texture",
        ],
    ),
    ("Body", &["soft_body"]),
    ("Scatter", &["multi_tap_smear", "multiband_diffusion"]),
    ("Halo", &["harmonic_halo", "spectral_resonance"]),
];

fn average(chain: &ChainDefinition, ids: &[&str]) -> Option<f32> {
    let mut sum = 0.0;
    let mut count = 0;
    for slot in &chain.modules {
        if !slot.bypass && ids.contains(&slot.effect.id()) {
            sum += slot.mix;
            count += 1;
        }
    }
    (count > 0).then(|| sum / count as f32)
}

fn set_amount(chain: &mut ChainDefinition, ids: &[&str], target: f32) {
    for slot in &mut chain.modules {
        if !slot.bypass && ids.contains(&slot.effect.id()) {
            slot.mix = target.clamp(0.0, 1.0);
        }
    }
}

pub(super) fn draw(ui: &mut egui::Ui, chain: &mut ChainDefinition) {
    ui.collapsing("Texture Macro — selected chain", |ui| {
        ui.label("Group wet amounts. Moving a knob sets the matching active slots to the same Mix; no effects are added or enabled.");
        ui.horizontal_wrapped(|ui| {
            for &(name, ids) in GROUPS {
                let amount = average(chain, ids);
                let mut value = amount.unwrap_or(0.0);
                if Knob::new(name, &mut value, Scale::linear(0.0, 1.0))
                    .unit("%")
                    .display_factor(100.0)
                    .decimals(0)
                    .enabled(amount.is_some())
                    .show(ui)
                    .changed
                {
                    set_amount(chain, ids, value);
                }
            }
        });
        ui.separator();
        ui.label("Shape: sets linked DSP parameters to a common normalized value. Mix, bypass and routing remain unchanged.");
        ui.horizontal_wrapped(|ui| {
            for &(name, ids) in GROUPS {
                let amount = macro_shape::amount(chain, ids);
                let mut value = amount.unwrap_or(0.0);
                let label = format!("{name} Shape");
                if Knob::new(&label, &mut value, Scale::linear(0.0, 1.0))
                    .unit("%")
                    .display_factor(100.0)
                    .decimals(0)
                    .enabled(amount.is_some())
                    .show(ui)
                    .changed
                {
                    macro_shape::set(chain, ids, value);
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_effects::{Effect, Texture};
    use reverb_engine::chains::EffectSlot;

    #[test]
    fn group_changes_only_matching_enabled_slots() {
        let cloud = Effect::Texture(Texture::Cloud {
            smear_ms: 100.0,
            stages: 4,
            diffusion: 0.7,
        });
        let slot = |effect, mix, bypass| EffectSlot {
            effect,
            mix,
            bypass,
        };
        let mut chain = ChainDefinition {
            modules: vec![
                slot(cloud.clone(), 0.2, false),
                slot(cloud, 0.7, true),
                slot(Effect::Saturation { drive: 1.0 }, 0.4, false),
            ],
            mix: 0.8,
            bypass: false,
        };
        let ids = GROUPS[0].1;
        assert_eq!(average(&chain, ids), Some(0.2));
        set_amount(&mut chain, ids, 0.9);
        assert_eq!(
            chain.modules.iter().map(|s| s.mix).collect::<Vec<_>>(),
            vec![0.9, 0.7, 0.4]
        );
        assert_eq!(chain.mix, 0.8);
        assert!(average(&chain, GROUPS[1].1).is_none());
    }

    #[test]
    fn shape_changes_linked_parameters_only() {
        let cloud = Effect::Texture(Texture::Cloud {
            smear_ms: 100.0,
            stages: 4,
            diffusion: 0.7,
        });
        let mut chain = ChainDefinition {
            modules: vec![
                EffectSlot {
                    effect: cloud.clone(),
                    mix: 0.4,
                    bypass: false,
                },
                EffectSlot {
                    effect: cloud,
                    mix: 0.8,
                    bypass: true,
                },
                EffectSlot {
                    effect: Effect::Saturation { drive: 1.0 },
                    mix: 0.6,
                    bypass: false,
                },
            ],
            mix: 0.9,
            bypass: false,
        };
        let before = chain.clone();
        let ids = GROUPS[0].1;
        assert!(macro_shape::amount(&chain, GROUPS[1].1).is_none());
        macro_shape::set(&mut chain, ids, f32::NAN);
        assert_eq!(chain, before);
        macro_shape::set(&mut chain, ids, 1.0);
        assert_eq!(
            chain.modules[0].effect,
            Effect::Texture(Texture::Cloud {
                smear_ms: 250.0,
                stages: 4,
                diffusion: 0.9,
            })
        );
        assert_eq!(chain.modules[0].mix, before.modules[0].mix);
        assert_eq!(&chain.modules[1..], &before.modules[1..]);
        assert_eq!(chain.mix, before.mix);
        assert_eq!(chain.bypass, before.bypass);
        assert_eq!(macro_shape::amount(&chain, ids), Some(1.0));
    }

    #[test]
    fn every_texture_shape_prepares_at_supported_rate_extremes() {
        use reverb_core::audio::{BusLayout, PrepareSpec};
        use reverb_effects::{StereoEffect, TEXTURE_IDS};
        for &id in TEXTURE_IDS {
            let effect = super::super::catalog::insertion(id).unwrap();
            let ids = GROUPS.iter().find(|(_, ids)| ids.contains(&id)).unwrap().1;
            let mut chain = ChainDefinition {
                modules: vec![EffectSlot {
                    effect,
                    mix: 1.0,
                    bypass: false,
                }],
                mix: 1.0,
                bypass: false,
            };
            assert!(macro_shape::amount(&chain, ids).is_some());
            for target in [0.0, 0.5, 1.0] {
                macro_shape::set(&mut chain, ids, target);
                for rate in [44_100.0, 192_000.0] {
                    let spec = PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).unwrap();
                    assert!(
                        StereoEffect::prepare(&chain.modules[0].effect, spec).is_ok(),
                        "{id} at {target}, {rate}"
                    );
                }
            }
        }
    }
}
