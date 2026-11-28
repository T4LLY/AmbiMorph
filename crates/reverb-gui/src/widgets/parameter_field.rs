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

/// Wrapping row whose items share a top edge. Use it for captioned fields:
/// in `horizontal_wrapped` a captioned group starts at the centre of the
/// current row and then grows the row, so each following group starts lower.
pub(crate) fn top_row<R>(
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.with_layout(
        egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true),
        add_contents,
    )
}

/// Read-only value under a caption, centred on the same line as field values.
pub(crate) fn readout(ui: &mut egui::Ui, caption_text: &str, text: impl Into<egui::WidgetText>) {
    ui.vertical(|ui| {
        caption(ui, caption_text);
        ui.allocate_ui_with_layout(
            egui::vec2(0.0, 24.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| ui.label(text),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captioned_items_in_a_top_row_share_their_top_edge() {
        let ctx = egui::Context::default();
        crate::theme::ensure(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 400.0),
            )),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let mut tops = Vec::new();
            let mut values = [1.0_f32; 4];
            let mut flag = false;
            top_row(ui, |ui| {
                for (i, value) in values.iter_mut().enumerate() {
                    let response = Field::new("Value", value, 0.0..=2.0).width(72.0).show(ui);
                    tops.push((i, response.rect.top()));
                }
                let group = ui.vertical(|ui| {
                    caption(ui, "Flag");
                    ui.checkbox(&mut flag, "Long checkbox label");
                });
                tops.push((9, group.response.rect.top() + 0.0));
            });
            // Field responses are the value boxes; all must sit on one line.
            let first = tops[0].1;
            for (i, top) in &tops[..4] {
                assert!((top - first).abs() < 0.5, "field {i} top {top} vs {first}");
            }
            // The checkbox group's caption starts where the field captions do.
            let caption_top = first - 6.0 - ui.text_style_height(&egui::TextStyle::Small);
            assert!((tops[4].1 - caption_top).abs() < 2.0, "{tops:?}");
        });
        output.drop_without_applying_deltas();
    }
}
