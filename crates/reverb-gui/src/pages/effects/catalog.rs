//! Lightweight FX offered by the editor, with categories for search.
//! Insertion values are the existing trial values, not approved defaults.
use reverb_core::module::ModuleDefinition;
use reverb_effects::{Effect, FilterKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Category {
    Diffusion,
    Filter,
    Modulation,
    Nonlinear,
    Dynamics,
}

impl Category {
    pub const ALL: [Self; 5] = [
        Self::Diffusion,
        Self::Filter,
        Self::Modulation,
        Self::Nonlinear,
        Self::Dynamics,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Diffusion => "Diffusion",
            Self::Filter => "Filter",
            Self::Modulation => "Modulation",
            Self::Nonlinear => "Nonlinear",
            Self::Dynamics => "Dynamics",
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

/// Trial insertion value for each catalogue id (same as v0.1.6).
pub(crate) fn insertion(id: &str) -> Option<Effect> {
    Some(match id {
        "allpass" => Effect::AllPass {
            samples: 23,
            coefficient: 0.6,
        },
        "nested_allpass" => Effect::NestedAllPass {
            outer_samples: 29,
            inner_samples: 13,
            outer: 0.55,
            inner: -0.3,
        },
        "dispersion" => Effect::Dispersion {
            sections: vec![(7, 0.5), (19, -0.4)],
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
            base_samples: 30.0,
            depth_samples: 10.0,
            hz: 200.0,
        },
        "frequency_shift" => Effect::FrequencyShift {
            half_taps: 24,
            hz: 50.0,
        },
        "ring_modulation" => Effect::RingModulation { hz: 30.0 },
        "saturation" => Effect::Saturation { drive: 1.5 },
        "envelope_gate" => Effect::EnvelopeGate {
            threshold: 0.01,
            release: 0.99,
        },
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
        for &id in reverb_effects::LIGHTWEIGHT {
            let effect = insertion(id).unwrap_or_else(|| panic!("{id} missing"));
            assert_eq!(effect.id(), id);
            assert_ne!(info(id).0, "Experimental");
        }
        assert!(insertion("pitch_shift").is_none());
        assert_eq!(search("").len(), reverb_effects::LIGHTWEIGHT.len());
        let filters = search("filter");
        assert!(filters.iter().all(|(_, _, c)| *c == Category::Filter));
        assert!(search("PHAS").iter().any(|(id, _, _)| *id == "phaser"));
    }
}
