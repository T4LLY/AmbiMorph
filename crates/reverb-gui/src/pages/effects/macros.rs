//! Non-destructive group mix controls for the selected chain. No duplicate
//! persistent macro state: values are derived from the actual effect slots.
use crate::widgets::{Knob, Scale};
use reverb_core::module::ModuleDefinition;
use reverb_engine::chains::ChainDefinition;

const GROUPS: &[(&str, &[&str])] = &[
    ("Cloud", &["cloud_diffuser", "cross_diffusion"]),
    ("Bloom", &["bloom", "dual_tank"]),
    ("Motion", &["organic_modulation", "spatial_drift"]),
    ("Softness", &["dark_velvet", "transient_softener"]),
    (
        "Mist",
        &[
            "spectral_mist",
            "granular_cloud",
            "reverse_cloud",
            "temporal_stretch",
        ],
    ),
    ("Body", &["soft_body"]),
    ("Scatter", &["multi_tap_smear", "multiband_diffusion"]),
    ("Halo", &["harmonic_halo"]),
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
}
