//! FX offered by the editor, with categories for search.
//! Insertion values are the existing trial values, not approved defaults.
use reverb_core::module::ModuleDefinition;
use reverb_effects::{Effect, FilterKind, Texture};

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

fn filter(kind: FilterKind) -> Effect {
    Effect::Filter {
        kind,
        hz: 1300.0,
        q: 1.4,
        db: 0.0,
    }
}

/// Trial insertion values; saved presets are unchanged.
pub(crate) fn insertion(id: &str) -> Option<Effect> {
    Some(match id {
        "allpass" => Effect::AllPass {
            samples: 720,
            coefficient: 0.6,
        },
        "nested_allpass" => Effect::NestedAllPass {
            outer_samples: 1200,
            inner_samples: 431,
            outer: 0.55,
            inner: -0.3,
        },
        "dispersion" => Effect::Dispersion {
            sections: vec![
                (137, 0.6),
                (263, -0.65),
                (479, 0.7),
                (691, -0.6),
                (997, 0.65),
                (1423, -0.7),
            ],
        },
        "velvet_diffusion" => Effect::VelvetDiffusion {
            taps: vec![(0, 0.4), (13, -0.4), (31, 0.3)],
        },
        "lowpass" => filter(FilterKind::LowPass),
        "highpass" => filter(FilterKind::HighPass),
        "low_shelf" => filter(FilterKind::LowShelf),
        "high_shelf" => filter(FilterKind::HighShelf),
        "bell" => filter(FilterKind::Bell),
        "notch" => filter(FilterKind::Notch),
        "resonator" => filter(FilterKind::Resonator),
        "formant" => Effect::Formant {
            first_hz: 550.0,
            second_hz: 1200.0,
            q: 3.0,
        },
        "phaser" => Effect::Phaser {
            stages: 4,
            center: 0.4,
            depth: 0.3,
            hz: 2.0,
        },
        "delay_modulation" => Effect::DelayModulation {
            base_samples: 160.0,
            depth_samples: 96.0,
            hz: 0.3,
        },
        "frequency_shift" => Effect::FrequencyShift {
            half_taps: 24,
            hz: 0.5,
        },
        "ring_modulation" => Effect::RingModulation { hz: 30.0 },
        "saturation" => Effect::Saturation { drive: 1.5 },
        "envelope_gate" => Effect::EnvelopeGate {
            threshold: 0.01,
            release: 0.99,
        },
        "pitch_shift" => Effect::PitchShift {
            block: 2048,
            ratio: 1.5,
        },
        "granular" => Effect::Granular {
            block: 4096,
            grain: 2048,
            ratio: 0.85,
        },
        "reverse" => Effect::Reverse { block: 4096 },
        "spectral_shift" => Effect::SpectralShift {
            block: 2048,
            bins: 3,
        },
        "spectral_blur" => Effect::SpectralBlur {
            block: 2048,
            radius: 3,
        },
        "harmonic_resonance" => Effect::HarmonicResonance {
            block: 4096,
            fundamental: 220.0,
            amount: 0.7,
        },
        "cloud_diffuser" => Effect::Texture(Texture::Cloud {
            smear_ms: 120.0,
            stages: 6,
            diffusion: 0.72,
        }),
        "bloom" => Effect::Texture(Texture::Bloom {
            rise_ms: 180.0,
            density: 96,
        }),
        "organic_modulation" => Effect::Texture(Texture::Organic {
            depth_ms: 2.0,
            rate_hz: 0.3,
            voices: 4,
        }),
        "dark_velvet" => Effect::Texture(Texture::DarkVelvet {
            smear_ms: 100.0,
            density: 96,
            color_hz: 2800.0,
        }),
        "multi_tap_smear" => Effect::Texture(Texture::MultiTap {
            smear_ms: 90.0,
            density: 48,
        }),
        "multiband_diffusion" => Effect::Texture(Texture::Multiband {
            smear_ms: 150.0,
            crossover_hz: 1200.0,
            high_ratio: 0.5,
        }),
        "granular_cloud" => Effect::Texture(Texture::Granular {
            grain_ms: 120.0,
            jitter_ms: 100.0,
            cents: 15.0,
            voices: 8,
        }),
        "spectral_mist" => Effect::Texture(Texture::Spectral {
            block: 2048,
            radius: 4,
            persistence: 0.75,
        }),
        "harmonic_halo" => Effect::Texture(Texture::Halo {
            grain_ms: 80.0,
            cents: 12.0,
            voices: 4,
        }),
        "reverse_cloud" => Effect::Texture(Texture::Reverse {
            grain_ms: 180.0,
            jitter_ms: 80.0,
            voices: 6,
        }),
        "soft_body" => Effect::Texture(Texture::Body {
            drive: 2.0,
            color_hz: 1000.0,
        }),
        "transient_softener" => Effect::Texture(Texture::Softener {
            attack_ms: 3.0,
            amount: 0.6,
        }),
        "temporal_stretch" => Effect::Texture(Texture::Stretch {
            grain_ms: 160.0,
            factor: 2.5,
            voices: 8,
        }),
        "slow_frequency_drift" => Effect::Texture(Texture::SlowDrift {
            depth_hz: 1.2,
            rate_hz: 0.18,
        }),
        "spectral_resonance" => Effect::Texture(Texture::Resonance {
            fundamental_hz: 220.0,
            decay_s: 0.7,
            amount: 0.7,
            harmonics: 8,
        }),
        "dynamic_swell" => Effect::Texture(Texture::Swell {
            rise_ms: 180.0,
            release_ms: 120.0,
            amount: 0.85,
        }),
        "infinite_texture" => Effect::Texture(Texture::Infinite {
            size_ms: 120.0,
            sustain: 0.995,
            injection: 0.35,
        }),
        "spatial_drift" => Effect::Texture(Texture::Spatial {
            rate_hz: 0.18,
            depth: 0.6,
        }),
        "cross_diffusion" => Effect::Texture(Texture::Cross {
            smear_ms: 100.0,
            diffusion: 0.65,
            coupling: 0.8,
        }),
        "dual_tank" => Effect::Texture(Texture::DualTank {
            short_s: 1.8,
            long_s: 6.5,
            size: 1.0,
            balance: 0.65,
        }),
        _ => return None,
    })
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
