//! Peak meters in dBFS; silence and overload are explicitly distinguished.
use crate::theme::palette;

fn db(peak: f32) -> f32 {
    if peak.is_finite() && peak > 0.0 {
        20.0 * peak.log10()
    } else {
        f32::NEG_INFINITY
    }
}

pub(crate) fn show(ui: &mut egui::Ui, name: &str, peaks: [f32; 2], active: bool) {
    ui.vertical(|ui| {
        ui.label(name);
        for (channel, peak) in ["L", "R"].into_iter().zip(peaks) {
            let level = db(peak);
            let fraction = ((level + 60.0) / 60.0).clamp(0.0, 1.0);
            let text = if !active {
                format!("{channel} —")
            } else if level.is_finite() {
                format!("{channel} {level:.1} dBFS")
            } else {
                format!("{channel} −∞ dBFS")
            };
            let color = if level >= 0.0 {
                palette::ERROR
            } else {
                palette::ACCENT
            };
            ui.add(
                egui::ProgressBar::new(if active { fraction } else { 0.0 })
                    .desired_width(120.0)
                    .fill(color)
                    .text(text),
            );
        }
    });
}

pub(crate) fn transition_name(stage: u32) -> &'static str {
    match stage {
        1 => "Old tail held",
        2 => "Graph crossfade",
        3 => "Line FX crossfade",
        _ => "Idle",
    }
}
