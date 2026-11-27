//! Rotary control for continuous values with a precise numeric field below.
//!
//! Interaction rules (design.md §4): vertical drag, Shift for 1/10 speed,
//! mouse wheel, double-click resets to an approved default, arrow keys when
//! focused, direct numeric entry in the field.
use crate::theme::palette;
use egui::{Color32, Key, Sense, Stroke, Vec2, pos2, vec2};
use std::f32::consts::PI;

/// Value mapping between a parameter range and the unit interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scale {
    pub min: f32,
    pub max: f32,
    pub log: bool,
}

impl Scale {
    pub const fn linear(min: f32, max: f32) -> Self {
        Self {
            min,
            max,
            log: false,
        }
    }
    pub const fn log(min: f32, max: f32) -> Self {
        Self {
            min,
            max,
            log: true,
        }
    }
    pub fn to_norm(self, value: f32) -> f32 {
        let value = value.clamp(self.min, self.max);
        let t = if self.log && self.min > 0.0 {
            (value / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / (self.max - self.min)
        };
        if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
    pub fn value_at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let value = if self.log && self.min > 0.0 {
            self.min * (self.max / self.min).powf(t)
        } else {
            self.min + t * (self.max - self.min)
        };
        value.clamp(self.min, self.max)
    }
}

/// What happened to a knob this frame. Host parameters need the gesture
/// boundaries; graph settings only need `changed`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KnobOutput {
    pub changed: bool,
    pub drag_started: bool,
    pub dragging: bool,
    pub drag_stopped: bool,
}

pub(crate) struct Knob<'a> {
    label: &'a str,
    value: &'a mut f32,
    scale: Scale,
    unit: &'a str,
    decimals: usize,
    default: Option<f32>,
    enabled: bool,
    tooltip: Option<&'a str>,
    display: f32,
}

impl<'a> Knob<'a> {
    pub fn new(label: &'a str, value: &'a mut f32, scale: Scale) -> Self {
        Self {
            label,
            value,
            scale,
            unit: "",
            decimals: 1,
            default: None,
            enabled: true,
            tooltip: None,
            display: 1.0,
        }
    }
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }
    /// Approved default for double-click reset. `None` disables the reset.
    pub fn default_value(mut self, default: Option<f32>) -> Self {
        self.default = default;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn tooltip(mut self, text: &'a str) -> Self {
        self.tooltip = Some(text);
        self
    }
    /// Display multiplier for the numeric field (e.g. 100 for ratio → %).
    pub fn display_factor(mut self, factor: f32) -> Self {
        self.display = factor;
        self
    }

    pub fn show(self, ui: &mut egui::Ui) -> KnobOutput {
        let mut out = KnobOutput::default();
        let Self {
            label,
            value,
            scale,
            unit,
            decimals,
            default,
            enabled,
            tooltip,
            display,
        } = self;
        ui.vertical_centered(|ui| {
            ui.set_width(84.0);
            let diameter = 46.0;
            let (rect, response) = ui.allocate_exact_size(
                Vec2::splat(diameter + 6.0),
                if enabled {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            );
            let before = *value;
            if enabled {
                let fine = ui.input(|i| i.modifiers.shift);
                let speed = if fine { 0.1 } else { 1.0 };
                if response.dragged() {
                    let delta = -response.drag_delta().y / 200.0 * speed;
                    *value = scale.value_at(scale.to_norm(*value) + delta);
                }
                if response.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll != 0.0 {
                        *value = scale.value_at(scale.to_norm(*value) + scroll / 1500.0 * speed);
                        ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
                    }
                }
                if response.clicked() {
                    response.request_focus();
                }
                if response.has_focus() {
                    let step = 0.01 * speed;
                    let delta = ui.input(|i| {
                        let up = i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowRight);
                        let down = i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowLeft);
                        f32::from(u8::from(up)) - f32::from(u8::from(down))
                    });
                    if delta != 0.0 {
                        *value = scale.value_at(scale.to_norm(*value) + delta * step);
                    }
                }
                if response.double_clicked()
                    && let Some(default) = default
                {
                    *value = default;
                }
            }
            out.drag_started = response.drag_started();
            out.dragging = response.dragged();
            out.drag_stopped = response.drag_stopped();
            paint(
                ui,
                rect,
                scale.to_norm(*value),
                enabled,
                response.has_focus(),
            );
            let hover = match (tooltip, default) {
                (Some(text), Some(d)) => format!("{text}\nDouble-click: reset to {d}{unit}"),
                (Some(text), None) => text.to_string(),
                (None, Some(d)) => {
                    format!("Drag, wheel or arrows; Shift = fine. Double-click: reset to {d}{unit}")
                }
                (None, None) => "Drag, wheel or arrows; Shift = fine".to_string(),
            };
            response.on_hover_text(hover);
            out.changed |= *value != before;
            ui.label(egui::RichText::new(label).small().color(palette::TEXT_DIM));
            let mut shown = *value * display;
            let field = ui.add_enabled(
                enabled,
                egui::DragValue::new(&mut shown)
                    .range(scale.min * display..=scale.max * display)
                    .clamp_existing_to_range(false)
                    .speed(((scale.max - scale.min) * display / 400.0).max(0.001))
                    .max_decimals(decimals)
                    .suffix(if unit.is_empty() {
                        String::new()
                    } else {
                        format!(" {unit}")
                    }),
            );
            if field.changed() {
                *value = (shown / display).clamp(scale.min, scale.max);
                out.changed = true;
            }
        });
        out
    }
}

fn paint(ui: &egui::Ui, rect: egui::Rect, t: f32, enabled: bool, focused: bool) {
    let painter = ui.painter_at(rect.expand(2.0));
    let center = rect.center();
    let radius = rect.width() * 0.5 - 3.0;
    let start = 0.75 * PI;
    let sweep = 1.5 * PI;
    let arc = |from: f32, to: f32| -> Vec<egui::Pos2> {
        let steps = 40;
        (0..=steps)
            .map(|i| {
                let a = from + (to - from) * i as f32 / steps as f32;
                pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect()
    };
    let accent = if enabled {
        palette::ACCENT
    } else {
        palette::TEXT_DIM
    };
    painter.add(egui::Shape::line(
        arc(start, start + sweep),
        Stroke::new(5.0, palette::CONTROL),
    ));
    if t > 0.0 {
        painter.add(egui::Shape::line(
            arc(start, start + sweep * t),
            Stroke::new(5.0, accent),
        ));
    }
    painter.circle_filled(center, radius - 6.0, palette::CONTROL_HOVER);
    if focused {
        painter.circle_stroke(center, radius - 6.0, Stroke::new(1.5, palette::ACCENT));
    }
    let angle = start + sweep * t;
    let dir = vec2(angle.cos(), angle.sin());
    painter.line_segment(
        [
            center + dir * (radius - 16.0),
            center + dir * (radius - 8.0),
        ],
        Stroke::new(2.5, Color32::WHITE),
    );
}

#[cfg(test)]
mod tests {
    use super::Scale;

    #[test]
    fn linear_and_log_round_trip() {
        for scale in [Scale::linear(-60.0, 12.0), Scale::log(0.1, 120.0)] {
            for t in [0.0, 0.25, 0.5, 0.9, 1.0] {
                let v = scale.value_at(t);
                assert!((scale.to_norm(v) - t).abs() < 1e-4, "{scale:?} {t}");
            }
        }
        assert_eq!(Scale::log(0.1, 120.0).value_at(2.0), 120.0);
        assert_eq!(Scale::linear(0.0, 100.0).to_norm(f32::NAN), 0.0);
        let log = Scale::log(1.0, 100.0);
        assert!((log.value_at(0.5) - 10.0).abs() < 1e-3);
    }
}
