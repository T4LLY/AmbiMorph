use crate::widgets::{Field, Knob, Scale};
use reverb_effects::Texture;

pub(super) fn block_size(ui: &mut egui::Ui, block: &mut usize, min: usize) {
    egui::ComboBox::from_id_salt("fft_block")
        .selected_text(format!("{block} samples"))
        .show_ui(ui, |ui| {
            for n in [16, 32, 64, 128, 256, 512, 1024, 2048, 4096] {
                if n >= min {
                    ui.selectable_value(block, n, format!("{n} samples"));
                }
            }
        });
}
fn knob(ui: &mut egui::Ui, name: &str, x: &mut f32, min: f32, max: f32, unit: &'static str) {
    Knob::new(name, x, Scale::linear(min, max))
        .unit(unit)
        .show(ui);
}
fn number(ui: &mut egui::Ui, name: &str, x: &mut usize, min: usize, max: usize) {
    Field::new(name, x, min..=max).show(ui);
}
fn smear(ui: &mut egui::Ui, x: &mut f32) {
    knob(ui, "Smear", x, 5.0, 250.0, "ms");
}
fn grain(ui: &mut egui::Ui, x: &mut f32) {
    knob(ui, "Grain", x, 20.0, 300.0, "ms");
}
fn jitter(ui: &mut egui::Ui, x: &mut f32) {
    knob(ui, "Jitter", x, 0.0, 500.0, "ms");
}
fn cents(ui: &mut egui::Ui, x: &mut f32) {
    Knob::new("Detune", x, Scale::linear(0.0, 1200.0))
        .unit("cent")
        .show(ui);
}
fn voices(ui: &mut egui::Ui, x: &mut usize) {
    number(ui, "Voices", x, 2, 16);
}
fn color(ui: &mut egui::Ui, x: &mut f32) {
    Knob::new("Color", x, Scale::log(100.0, 12000.0))
        .unit("Hz")
        .show(ui);
}
pub(super) fn draw(ui: &mut egui::Ui, t: &mut Texture) {
    ui.horizontal_wrapped(|ui| match t {
        Texture::Cloud {
            smear_ms,
            stages,
            diffusion,
        } => {
            smear(ui, smear_ms);
            number(ui, "Stages", stages, 2, 8);
            knob(ui, "Diffusion", diffusion, 0.1, 0.9, "");
        }
        Texture::Bloom { rise_ms, density } => {
            knob(ui, "Rise", rise_ms, 20.0, 500.0, "ms");
            number(ui, "Taps", density, 8, 128);
        }
        Texture::Organic {
            depth_ms,
            rate_hz,
            voices: v,
        } => {
            knob(ui, "Depth", depth_ms, 0.05, 5.0, "ms");
            Knob::new("Rate", rate_hz, Scale::log(0.02, 3.0))
                .unit("Hz")
                .show(ui);
            voices(ui, v);
        }
        Texture::DarkVelvet {
            smear_ms,
            density,
            color_hz,
        } => {
            smear(ui, smear_ms);
            number(ui, "Taps", density, 8, 128);
            color(ui, color_hz);
        }
        Texture::MultiTap { smear_ms, density } => {
            smear(ui, smear_ms);
            number(ui, "Taps", density, 8, 128);
        }
        Texture::Multiband {
            smear_ms,
            crossover_hz,
            high_ratio,
        } => {
            smear(ui, smear_ms);
            Knob::new("Crossover", crossover_hz, Scale::log(100.0, 10000.0))
                .unit("Hz")
                .show(ui);
            knob(ui, "High ratio", high_ratio, 0.1, 2.0, "x");
        }
        Texture::Granular {
            grain_ms,
            jitter_ms,
            cents: c,
            voices: v,
        } => {
            grain(ui, grain_ms);
            jitter(ui, jitter_ms);
            cents(ui, c);
            voices(ui, v);
        }
        Texture::Spectral {
            block,
            radius,
            persistence,
        } => {
            block_size(ui, block, 256);
            number(ui, "Blur bins", radius, 1, 32);
            knob(ui, "Persistence", persistence, 0.0, 0.98, "");
        }
        Texture::Halo {
            grain_ms,
            cents: c,
            voices: v,
        } => {
            grain(ui, grain_ms);
            cents(ui, c);
            voices(ui, v);
        }
        Texture::Reverse {
            grain_ms,
            jitter_ms,
            voices: v,
        } => {
            grain(ui, grain_ms);
            jitter(ui, jitter_ms);
            voices(ui, v);
        }
        Texture::Body { drive, color_hz } => {
            knob(ui, "Drive", drive, 1.0, 8.0, "x");
            color(ui, color_hz);
        }
        Texture::Stretch {
            grain_ms,
            factor,
            voices: v,
        } => {
            grain(ui, grain_ms);
            knob(ui, "Local stretch", factor, 1.0, 4.0, "x");
            voices(ui, v);
        }
        Texture::SlowDrift { depth_hz, rate_hz } => {
            knob(ui, "Shift depth", depth_hz, 0.0, 5.0, "Hz");
            knob(ui, "Rate", rate_hz, 0.02, 2.0, "Hz");
        }
        Texture::Resonance {
            fundamental_hz,
            decay_s,
            amount,
            harmonics,
        } => {
            Knob::new("Fundamental", fundamental_hz, Scale::log(55.0, 880.0))
                .unit("Hz")
                .show(ui);
            knob(ui, "Decay", decay_s, 0.05, 4.0, "s");
            knob(ui, "Amount", amount, 0.0, 1.0, "");
            number(ui, "Harmonics", harmonics, 1, 16);
        }
        Texture::Swell {
            rise_ms,
            release_ms,
            amount,
        } => {
            knob(ui, "Rise", rise_ms, 20.0, 2000.0, "ms");
            knob(ui, "Release", release_ms, 20.0, 2000.0, "ms");
            knob(ui, "Amount", amount, 0.0, 1.0, "");
        }
        Texture::Infinite {
            size_ms,
            sustain,
            injection,
        } => {
            knob(ui, "Size", size_ms, 20.0, 250.0, "ms");
            knob(ui, "Sustain", sustain, 0.0, 1.0, "");
            knob(ui, "Injection", injection, 0.05, 1.0, "");
            ui.label("1.0: continuous recirculation, not capture Freeze.");
        }
        Texture::Spatial { rate_hz, depth } => {
            Knob::new("Rate", rate_hz, Scale::log(0.02, 3.0))
                .unit("Hz")
                .show(ui);
            knob(ui, "Depth", depth, 0.0, 1.0, "");
        }
        Texture::Cross {
            smear_ms,
            diffusion,
            coupling,
        } => {
            smear(ui, smear_ms);
            knob(ui, "Diffusion", diffusion, 0.1, 0.9, "");
            knob(ui, "Coupling", coupling, 0.0, 1.0, "");
        }
        Texture::DualTank {
            short_s,
            long_s,
            size,
            balance,
        } => {
            knob(ui, "Short decay", short_s, 0.1, 20.0, "s");
            *short_s = short_s.min(*long_s);
            knob(ui, "Long decay", long_s, (*short_s).max(0.1), 60.0, "s");
            knob(ui, "Size", size, 0.5, 2.0, "x");
            knob(ui, "Balance", balance, 0.0, 1.0, "");
        }
        Texture::Softener { attack_ms, amount } => {
            knob(ui, "Time", attack_ms, 0.1, 30.0, "ms");
            knob(ui, "Amount", amount, 0.0, 1.0, "");
        }
    });
}
