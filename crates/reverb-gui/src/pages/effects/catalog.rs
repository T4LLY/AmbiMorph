//! FX offered by the editor, with categories for search.
//! Insertion values are the existing trial values, not approved defaults.
use reverb_core::module::ModuleDefinition;
use reverb_effects::Effect;
pub(crate) use reverb_effects::trial_effect as insertion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Category {
    Diffusion,
    Filter,
    Modulation,
    Nonlinear,
    Dynamics,
    Texture,
    Spectral,
    Pitch,
}

impl Category {
    pub const ALL: [Self; 8] = [
        Self::Diffusion,
        Self::Filter,
        Self::Modulation,
        Self::Nonlinear,
        Self::Dynamics,
        Self::Texture,
        Self::Spectral,
        Self::Pitch,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Diffusion => "Diffusion",
            Self::Filter => "Filter",
            Self::Modulation => "Modulation",
            Self::Nonlinear => "Nonlinear",
            Self::Dynamics => "Dynamics",
            Self::Texture => "Texture",
            Self::Spectral => "Spectral",
            Self::Pitch => "Pitch",
        }
    }
}

pub(crate) fn info(id: &str) -> (&'static str, Category) {
    match id {
        "allpass" => ("All-pass", Category::Diffusion),
        "nested_allpass" => ("Nested All-pass", Category::Diffusion),
        "dispersion" => ("Dispersion", Category::Diffusion),
        "velvet_diffusion" => ("Velvet Diffusion", Category::Diffusion),
        "lowpass" => ("Low-pass", Category::Filter),
        "highpass" => ("High-pass", Category::Filter),
        "low_shelf" => ("Low Shelf", Category::Filter),
        "high_shelf" => ("High Shelf", Category::Filter),
        "bell" => ("Bell", Category::Filter),
        "notch" => ("Notch", Category::Filter),
        "resonator" => ("Resonator", Category::Filter),
        "formant" => ("Formant", Category::Filter),
        "phaser" => ("Phaser", Category::Modulation),
        "delay_modulation" => ("Delay Modulation", Category::Modulation),
        "frequency_shift" => ("Frequency Shift", Category::Modulation),
        "ring_modulation" => ("Ring Modulation", Category::Modulation),
        "saturation" => ("Saturation", Category::Nonlinear),
        "envelope_gate" => ("Envelope Gate", Category::Dynamics),
        "pitch_shift" => ("Pitch Shift (Block)", Category::Pitch),
        "granular" => ("Granular (Block)", Category::Texture),
        "reverse" => ("Reverse (Block)", Category::Texture),
        "spectral_shift" => ("Spectral Shift (Block)", Category::Spectral),
        "spectral_blur" => ("Spectral Blur (Block)", Category::Spectral),
        "harmonic_resonance" => ("Harmonic Resonance (Block)", Category::Spectral),
        "cloud_diffuser" => ("Cloud Diffuser", Category::Texture),
        "bloom" => ("Bloom", Category::Texture),
        "organic_modulation" => ("Organic Modulation", Category::Modulation),
        "dark_velvet" => ("Dark Velvet", Category::Texture),
        "multi_tap_smear" => ("Multi-Tap Smear", Category::Diffusion),
        "multiband_diffusion" => ("Multiband Diffusion", Category::Diffusion),
        "granular_cloud" => ("Granular Cloud", Category::Texture),
        "spectral_mist" => ("Spectral Mist", Category::Spectral),
        "harmonic_halo" => ("Harmonic Halo", Category::Pitch),
        "reverse_cloud" => ("Reverse Cloud", Category::Texture),
        "soft_body" => ("Soft Body", Category::Nonlinear),
        "transient_softener" => ("Transient Softener", Category::Dynamics),
        "temporal_stretch" => ("Temporal Stretch (Texture)", Category::Texture),
        "slow_frequency_drift" => ("Slow Frequency Drift", Category::Modulation),
        "spectral_resonance" => ("Spectral Resonance", Category::Spectral),
        "dynamic_swell" => ("Dynamic Swell", Category::Dynamics),
        "infinite_texture" => ("Infinite Texture", Category::Texture),
        "spatial_drift" => ("Spatial Drift", Category::Modulation),
        "cross_diffusion" => ("Cross Diffusion", Category::Diffusion),
        "dual_tank" => ("Dual Tank (Auxiliary)", Category::Texture),
        _ => ("Experimental", Category::Nonlinear),
    }
}

pub(crate) fn name(effect: &Effect) -> &'static str {
    info(effect.id()).0
}

pub(crate) fn category(effect: &Effect) -> Category {
    info(effect.id()).1
}

/// Catalogue entries matching `query` (case-insensitive, name or category).
pub(crate) fn search(query: &str) -> Vec<(&'static str, &'static str, Category)> {
    let query = query.trim().to_lowercase();
    reverb_effects::LIGHTWEIGHT
        .iter()
        .chain(reverb_effects::HIGH_COST)
        .chain(reverb_effects::TEXTURE_IDS)
        .map(|&id| {
            let (name, category) = info(id);
            (id, name, category)
        })
        .filter(|(_, name, category)| {
            query.is_empty()
                || name.to_lowercase().contains(&query)
                || category.label().to_lowercase().contains(&query)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lightweight_effect_is_offered_and_round_trips() {
        for &id in reverb_effects::LIGHTWEIGHT
            .iter()
            .chain(reverb_effects::HIGH_COST)
            .chain(reverb_effects::TEXTURE_IDS)
        {
            let effect = insertion(id).unwrap_or_else(|| panic!("{id} missing"));
            assert_eq!(effect.id(), id);
            assert_ne!(info(id).0, "Experimental");
        }
        assert_eq!(
            search("").len(),
            reverb_effects::LIGHTWEIGHT.len()
                + reverb_effects::HIGH_COST.len()
                + reverb_effects::TEXTURE_IDS.len()
        );
        let filters = search("filter");
        assert!(filters.iter().all(|(_, _, c)| *c == Category::Filter));
        assert!(search("PHAS").iter().any(|(id, _, _)| *id == "phaser"));
    }
}
