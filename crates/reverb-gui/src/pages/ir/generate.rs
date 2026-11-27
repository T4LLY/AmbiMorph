//! Generation dialog: procedural IR, rectangular room IR and an independent
//! FDN rendering of the current settings. Starting values are explicit test
//! inputs (see phase-7-status.md), not product defaults.
use crate::theme;
use crate::widgets::{Field, caption};
use reverb_ir::offline::{NoiseBand, Procedural, Receiver, Reflection, Room, Wall};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    #[default]
    Procedural,
    Room,
    Render,
}

pub(crate) struct Form {
    pub kind: Kind,
    pub frames: usize,
    // Procedural
    pub seed: u64,
    pub edges: Vec<f64>,
    pub rt60: Vec<f64>,
    pub band_gain: Vec<f64>,
    pub stereo: bool,
    pub taps: Vec<(f64, f64)>,
    pub late_start: usize,
    pub attack: usize,
    // Room
    pub dimensions: [f64; 3],
    pub sources: Vec<[f64; 3]>,
    pub receivers: Vec<[f64; 3]>,
    pub speed: f64,
    pub absorption: [f64; 6],
    pub order: u32,
    pub direct: bool,
    pub reference: f64,
    // Render
    pub stimulus: f32,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            kind: Kind::Procedural,
            frames: 48_000,
            seed: 42,
            edges: vec![1000.0],
            rt60: vec![1.0, 0.5],
            band_gain: vec![0.1, 0.1],
            stereo: true,
            taps: vec![(12.5, 0.4)],
            late_start: 100,
            attack: 200,
            dimensions: [6.0, 5.0, 3.0],
            sources: vec![[1.0, 1.0, 1.0]],
            receivers: vec![[2.0, 2.0, 1.0]],
            speed: 343.0,
            absorption: [0.3; 6],
            order: 2,
            direct: false,
            reference: 1.0,
            stimulus: 1.0,
        }
    }
}

impl Form {
    pub fn procedural(&self, rate: u32) -> Procedural {
        let taps: Vec<Reflection> = self
            .taps
            .iter()
            .map(|&(delay_samples, gain)| Reflection {
                delay_samples,
                gain,
            })
            .collect();
        Procedural {
            rate,
            frames: self.frames,
            seed: self.seed,
            band_edges_hz: self.edges.clone(),
            bands: self
                .rt60
                .iter()
                .zip(&self.band_gain)
                .map(|(&rt60_seconds, &gain)| NoiseBand { rt60_seconds, gain })
                .collect(),
            reflections: vec![taps; if self.stereo { 2 } else { 1 }],
            late_start: self.late_start,
            attack_frames: self.attack,
        }
    }

    pub fn room(&self, rate: u32) -> Room {
        Room {
            rate,
            frames: self.frames,
            dimensions_m: self.dimensions,
            sources_m: self.sources.clone(),
            receivers: self
                .receivers
                .iter()
                .map(|&position_m| Receiver { position_m })
                .collect(),
            speed_m_s: self.speed,
            band_edges_hz: Vec::new(),
            walls: self.absorption.map(|a| Wall {
                absorption: vec![a],
            }),
            max_order: self.order,
            include_direct: self.direct,
            reference_distance_m: self.reference,
        }
    }

    /// Returns true when the user asked to start generation.
    pub fn show(&mut self, ui: &mut egui::Ui, rate: u32, can_start: bool) -> bool {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.kind, Kind::Procedural, "Procedural");
            ui.selectable_value(&mut self.kind, Kind::Room, "Rectangular room");
            ui.selectable_value(&mut self.kind, Kind::Render, "FDN render");
        });
        theme::note(
            ui,
            format!(
                "Rate {rate} Hz (current host/preview rate). Starting values are test inputs, not product defaults."
            ),
        );
        ui.horizontal_wrapped(|ui| {
            Field::new("Length", &mut self.frames, 1..=10_000_000)
                .unit("frames")
                .speed(100.0)
                .width(140.0)
                .show(ui);
            ui.vertical(|ui| {
                caption(ui, " ");
                ui.label(format!(
                    "{:.2} s",
                    self.frames as f64 / f64::from(rate.max(1))
                ));
            });
        });
        match self.kind {
            Kind::Procedural => self.procedural_form(ui),
            Kind::Room => self.room_form(ui),
            Kind::Render => {
                Field::new("Stimulus", &mut self.stimulus, -1.0..=1.0)
                    .speed(0.01)
                    .decimals(3)
                    .show(ui);
                theme::note(
                    ui,
                    "Renders a fresh, independent instance of the current editor settings (100% wet, unity output, no Freeze). Stereo records LL, LR, RL, RR. Nonlinear or time-varying FX make this a snapshot, not an equivalent transfer function.",
                );
            }
        }
        ui.add_enabled(can_start, egui::Button::new("Generate into selected slot"))
            .on_disabled_hover_text(
                "Select IR A or IR B, enter limits and wait for the current job",
            )
            .clicked()
    }

    fn procedural_form(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            Field::new("Seed", &mut self.seed, 0..=u64::MAX)
                .speed(1.0)
                .width(110.0)
                .show(ui);
            Field::new("Late start", &mut self.late_start, 0..=10_000_000)
                .unit("frames")
                .speed(5.0)
                .show(ui);
            Field::new("Attack", &mut self.attack, 0..=10_000_000)
                .unit("frames")
                .speed(5.0)
                .show(ui);
            ui.vertical(|ui| {
                caption(ui, "Channels");
                ui.checkbox(&mut self.stereo, "Stereo (independent noise)");
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Band edges");
            for (i, e) in self.edges.iter_mut().enumerate() {
                ui.push_id(("edge", i), |ui| {
                    ui.add(
                        egui::DragValue::new(e)
                            .range(20.0..=20_000.0)
                            .speed(5.0)
                            .suffix(" Hz"),
                    );
                });
            }
            if ui
                .add_enabled(self.edges.len() < 6, egui::Button::new("+").small())
                .clicked()
            {
                self.edges.push(
                    self.edges
                        .last()
                        .map_or(1000.0, |e| (e * 2.0).min(20_000.0)),
                );
                self.rt60.push(0.5);
                self.band_gain.push(0.1);
            }
            if ui
                .add_enabled(!self.edges.is_empty(), egui::Button::new("−").small())
                .clicked()
            {
                self.edges.pop();
                self.rt60.pop();
                self.band_gain.pop();
            }
        });
        for (i, (rt, gain)) in self.rt60.iter_mut().zip(&mut self.band_gain).enumerate() {
            ui.push_id(("band", i), |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Band {}", i + 1));
                    ui.add(
                        egui::DragValue::new(rt)
                            .range(0.01..=120.0)
                            .speed(0.01)
                            .prefix("RT60 ")
                            .suffix(" s"),
                    );
                    ui.add(
                        egui::DragValue::new(gain)
                            .range(0.0..=4.0)
                            .speed(0.005)
                            .prefix("gain "),
                    );
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Early taps");
            let mut remove = None;
            for (i, (delay, gain)) in self.taps.iter_mut().enumerate() {
                ui.push_id(("tap", i), |ui| {
                    ui.add(
                        egui::DragValue::new(delay)
                            .range(0.0..=1_000_000.0)
                            .speed(0.5)
                            .suffix(" smp"),
                    );
                    ui.add(
                        egui::DragValue::new(gain)
                            .range(-4.0..=4.0)
                            .speed(0.005)
                            .prefix("g "),
                    );
                    if ui.small_button("✖").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                self.taps.remove(i);
            }
            if ui
                .add_enabled(self.taps.len() < 64, egui::Button::new("+ Tap").small())
                .clicked()
            {
                self.taps
                    .push((self.taps.last().map_or(10.0, |t| t.0 * 1.5), 0.3));
            }
        });
    }

    fn room_form(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["Width X", "Depth Y", "Height Z"].into_iter().enumerate() {
                Field::new(label, &mut self.dimensions[i], 0.5..=200.0)
                    .unit("m")
                    .speed(0.05)
                    .decimals(2)
                    .width(90.0)
                    .show(ui);
            }
            Field::new("Speed of sound", &mut self.speed, 100.0..=2000.0)
                .unit("m/s")
                .speed(0.5)
                .width(110.0)
                .show(ui);
            Field::new("Max order", &mut self.order, 0..=50)
                .speed(0.1)
                .width(80.0)
                .show(ui);
            Field::new("Reference distance", &mut self.reference, 0.01..=100.0)
                .unit("m")
                .speed(0.01)
                .width(110.0)
                .show(ui);
            ui.vertical(|ui| {
                caption(ui, "Direct sound");
                ui.checkbox(&mut self.direct, "Include");
            });
        });
        for (title, points) in [
            ("Sources", &mut self.sources),
            ("Receivers", &mut self.receivers),
        ] {
            ui.horizontal_wrapped(|ui| {
                ui.label(title);
                for (i, p) in points.iter_mut().enumerate() {
                    ui.push_id((title, i), |ui| {
                        for (axis, v) in ["x", "y", "z"].into_iter().zip(p.iter_mut()) {
                            ui.add(
                                egui::DragValue::new(v)
                                    .range(0.0..=200.0)
                                    .speed(0.02)
                                    .prefix(format!("{axis} "))
                                    .suffix(" m"),
                            );
                        }
                        ui.separator();
                    });
                }
                if ui
                    .add_enabled(points.len() < 2, egui::Button::new("+").small())
                    .clicked()
                {
                    let last = points.last().copied().unwrap_or([1.0, 1.0, 1.0]);
                    points.push([last[0] + 0.5, last[1], last[2]]);
                }
                if ui
                    .add_enabled(points.len() > 1, egui::Button::new("−").small())
                    .clicked()
                {
                    points.pop();
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Wall energy absorption");
            for (label, a) in ["X−", "X+", "Y−", "Y+", "Z−", "Z+"]
                .into_iter()
                .zip(self.absorption.iter_mut())
            {
                ui.add(
                    egui::DragValue::new(a)
                        .range(0.0..=1.0)
                        .speed(0.005)
                        .prefix(format!("{label} ")),
                );
            }
        });
        theme::note(
            ui,
            "Image-source model, single band. No diffraction, air loss or directivity. Positions must lie inside the room.",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_values_build_valid_configs() {
        let form = Form::default();
        let p = form.procedural(48_000);
        assert_eq!(p.bands.len(), p.band_edges_hz.len() + 1);
        assert_eq!(p.reflections.len(), 2);
        let r = form.room(48_000);
        assert_eq!(r.walls.len(), 6);
        assert_eq!(r.sources_m.len(), 1);
        assert!(
            r.walls
                .iter()
                .all(|w| w.absorption.len() == r.band_edges_hz.len() + 1)
        );
    }
}
