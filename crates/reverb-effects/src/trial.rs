//! Shared trial insertion settings, not approved product defaults.
use crate::{Effect, FilterKind, Texture};

fn filter(kind: FilterKind) -> Effect {
    Effect::Filter {
        kind,
        hz: 1300.0,
        q: 1.4,
        db: 0.0,
    }
}

/// Trial insertion values; saved presets are unchanged.
pub fn trial_effect(id: &str) -> Option<Effect> {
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
