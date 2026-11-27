//! Approved catalogue and experimental prepared effect implementations.
mod block;
mod catalog;
mod effect;
mod filters;
mod moving;
mod texture;
mod time;
mod trial;
pub use catalog::Effect;
pub use filters::FilterKind;
pub use texture::{StereoEffect, StereoParameter, TEXTURE_IDS, Texture};
pub use trial::trial_effect;

pub const LIGHTWEIGHT: &[&str] = &[
    "allpass",
    "nested_allpass",
    "dispersion",
    "velvet_diffusion",
    "lowpass",
    "highpass",
    "low_shelf",
    "high_shelf",
    "bell",
    "notch",
    "resonator",
    "formant",
    "phaser",
    "delay_modulation",
    "frequency_shift",
    "ring_modulation",
    "saturation",
    "envelope_gate",
];

pub const HIGH_COST: &[&str] = &[
    "pitch_shift",
    "granular",
    "reverse",
    "spectral_shift",
    "spectral_blur",
    "harmonic_resonance",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn approved_catalogue_has_24_distinct_ids() {
        let ids: HashSet<_> = LIGHTWEIGHT.iter().chain(HIGH_COST).collect();
        assert_eq!(ids.len(), 24);
    }
}
