//! Labelled numeric entry with unit, range clamp and a reset menu.
use crate::theme::palette;
use egui::emath::Numeric;
use std::ops::RangeInclusive;

pub(crate) struct Field<'a, T: Numeric> {
    label: &'a str,
    value: &'a mut T,
    range: RangeInclusive<T>,
    unit: &'a str,
    speed: f64,
    decimals: Option<usize>,
    default: Option<T>,
    width: f32,
    tooltip: Option<&'a str>,
}

impl<'a, T: Numeric> Field<'a, T> {
    pub fn new(label: &'a str, value: &'a mut T, range: RangeInclusive<T>) -> Self {
        Self {
            label,
            value,
            range,
            unit: "",
            speed: 0.1,
            decimals: None,
            default: None,
            width: 120.0,
            tooltip: None,
        }
    }
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }
    pub fn speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }
    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }
    pub fn default_value(mut self, default: Option<T>) -> Self {
        self.default = default;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn tooltip(mut self, text: &'a str) -> Self {
        self.tooltip = Some(text);
        self
    }

    /// Label above a boxed value (the layout used in inspectors).
    pub fn show(self, ui: &mut egui::Ui) -> egui::Response {
        ui.allocate_ui_with_layout(
            egui::vec2(self.width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(self.width);
                ui.label(
                    egui::RichText::new(self.label)
                        .small()
                        .color(palette::TEXT_DIM),
                );
                self.value_only(ui)
            },
        )
        .inner
    }

    /// Label to the left of the value, for dense tables.
    pub fn show_inline(self, ui: &mut egui::Ui) -> egui::Response {
        ui.horizontal(|ui| {
            ui.label(self.label);
            self.value_only(ui)
        })
        .inner
    }

    fn value_only(self, ui: &mut egui::Ui) -> egui::Response {
        let value = self.value;
        let mut drag = egui::DragValue::new(&mut *value)
            .range(self.range)
            .clamp_existing_to_range(false)
            .speed(self.speed);
        if !self.unit.is_empty() {
            drag = drag.suffix(format!(" {}", self.unit));
        }
        if let Some(decimals) = self.decimals {
            drag = drag.max_decimals(decimals);
        }
        let mut response = ui.add_sized([self.width, 24.0], drag);
        if let Some(text) = self.tooltip {
            response = response.on_hover_text(text);
        }
        if let Some(default) = self.default {
            let mut reset = false;
            response.context_menu(|ui| {
                if ui.button("Reset to default").clicked() {
                    reset = true;
                    ui.close();
                }
            });
            if reset {
                *value = default;
                response.mark_changed();
            }
        }
        response
    }
}

/// Small caption used above non-numeric controls so they align with fields.
pub(crate) fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().color(palette::TEXT_DIM));
}
