use crate::Snapshot;
use reverb_core::decay::{DecayPoint, Shape};
use reverb_parameters::MAX_DECAY_POINTS;
use reverb_presets::{Reflections, Settings};

pub(crate) fn draw(
    ui: &mut egui::Ui,
    settings: &mut Settings,
    snapshot: &Snapshot<'_>,
    freeze: &mut u32,
) {
    ui.add(egui::Slider::new(&mut settings.mix, 0.0..=100.0).text("Dry/Wet %"));
    ui.add(egui::Slider::new(&mut settings.pre_delay_ms, 0.0..=500.0).text("Pre-delay ms"));
    ui.add(egui::Slider::new(&mut settings.input_gain_db, -60.0..=12.0).text("Wet input dB"));
    ui.add(
        egui::Slider::new(&mut settings.decay.seconds, 0.1..=120.0)
            .logarithmic(true)
            .text("Decay s"),
    );
    ui.add(egui::Slider::new(&mut settings.spatial.width, 0.0..=2.0).text("Width ×"));
    ui.label(format!(
        "Host output gain: {:.1} dB | bypass: {}",
        snapshot.gain, snapshot.bypass
    ));
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Early reflections (trial geometry)");
        ui.selectable_value(&mut settings.reflections, Reflections::Off, "Off");
        ui.selectable_value(
            &mut settings.reflections,
            Reflections::MultiTap,
            "Multi-tap",
        );
        ui.selectable_value(
            &mut settings.reflections,
            Reflections::Geometric,
            "Geometric",
        );
    });
    ui.add(egui::Slider::new(&mut settings.late_send, 0.0..=1.0).text("Late send"));
    ui.horizontal(|ui| {
        ui.label("Freeze (experimental, live)");
        ui.selectable_value(freeze, 0, "Off");
        ui.selectable_value(freeze, 1, "Static");
        ui.selectable_value(freeze, 2, "Dynamic");
    });
    if snapshot.freeze_status == 3 {
        ui.colored_label(
            egui::Color32::LIGHT_RED,
            "Freeze rejected: incompatible configuration",
        );
    }
    ui.label("Freeze must be released before queued graph changes can be applied.");
    ui.separator();
    ui.heading("Spectral Decay — target RT60");
    let rate = snapshot.spec.sample_rate();
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(100.0), 160.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    let mut points = Vec::with_capacity(128);
    for i in 0..128 {
        let t = i as f32 / 127.0;
        let frequency = 20.0 * 1000.0_f32.powf(t);
        if let Some(seconds) = settings.decay.target_seconds(rate, frequency) {
            let y = ((seconds.max(0.1) / 0.1).ln() / 1200.0_f32.ln()).clamp(0.0, 1.0);
            points.push(egui::pos2(
                rect.left() + t * rect.width(),
                rect.bottom() - y * rect.height(),
            ));
        }
    }
    if points.len() > 1 {
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(2.0, egui::Color32::LIGHT_BLUE),
        ));
    }
    ui.label("20 Hz — 20 kHz | 0.1 — 120 s (log axes; measured RT60 may differ)");
    let mut remove = None;
    for (i, p) in settings.decay.points.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut p.shape, Shape::Bell, "Bell");
                ui.selectable_value(&mut p.shape, Shape::LowShelf, "Low shelf");
                ui.selectable_value(&mut p.shape, Shape::HighShelf, "High shelf");
                ui.checkbox(&mut p.bypass, "Bypass");
                if ui.button("Remove").clicked() {
                    remove = Some(i);
                }
            });
            ui.add(
                egui::Slider::new(&mut p.frequency, 20.0..=20_000.0)
                    .logarithmic(true)
                    .text("Hz"),
            );
            ui.add(
                egui::Slider::new(&mut p.ratio, 0.01..=10.0)
                    .logarithmic(true)
                    .text("Decay ratio"),
            );
            ui.add(
                egui::Slider::new(&mut p.q, 0.1..=20.0)
                    .logarithmic(true)
                    .text("Q"),
            );
        });
    }
    if let Some(i) = remove {
        settings.decay.points.remove(i);
    }
    if ui
        .add_enabled(
            settings.decay.points.len() < MAX_DECAY_POINTS,
            egui::Button::new("Add decay point"),
        )
        .clicked()
    {
        settings.decay.points.push(DecayPoint {
            shape: Shape::Bell,
            frequency: 1000.0,
            ratio: 1.0,
            q: 0.707,
            bypass: false,
        });
    }
}
