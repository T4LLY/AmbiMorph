//! Plot of CPU load values sampled by the editor (not a benchmark).
use crate::theme::palette;
use egui::{Align2, FontId, Sense, Stroke, pos2, vec2};
use std::collections::VecDeque;

pub(crate) const CAPACITY: usize = 120;

#[derive(Default)]
pub(crate) struct LoadHistory {
    values: VecDeque<f32>,
    last_sample: f64,
}

impl LoadHistory {
    /// Records at most one value per 100 ms of editor time.
    pub fn sample(&mut self, now: f64, value: f32) {
        if now - self.last_sample < 0.1 {
            return;
        }
        self.last_sample = now;
        if self.values.len() == CAPACITY {
            self.values.pop_front();
        }
        self.values.push_back(if value.is_finite() {
            value.max(0.0)
        } else {
            0.0
        });
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn show(&self, ui: &mut egui::Ui, height: f32) {
        let (rect, _) = ui.allocate_exact_size(
            vec2(ui.available_width().max(200.0), height),
            Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, palette::FIELD);
        let top = self.values.iter().copied().fold(1.0_f32, f32::max) * 1.1;
        let y = |v: f32| rect.bottom() - (v / top).clamp(0.0, 1.0) * rect.height();
        painter.line_segment(
            [pos2(rect.left(), y(1.0)), pos2(rect.right(), y(1.0))],
            Stroke::new(1.0, palette::ERROR),
        );
        painter.text(
            pos2(rect.left() + 4.0, y(1.0) - 2.0),
            Align2::LEFT_BOTTOM,
            "100% (real time)",
            FontId::proportional(10.0),
            palette::TEXT_DIM,
        );
        if self.values.len() > 1 {
            let step = rect.width() / (CAPACITY - 1) as f32;
            let offset = CAPACITY - self.values.len();
            let points = self
                .values
                .iter()
                .enumerate()
                .map(|(i, &v)| pos2(rect.left() + (offset + i) as f32 * step, y(v)))
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.5, palette::ACCENT)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_bounded_and_rate_limited() {
        let mut history = LoadHistory::default();
        for i in 0..500 {
            history.sample(f64::from(i) * 0.2 + 1.0, f32::NAN);
        }
        assert_eq!(history.len(), CAPACITY);
        history.clear();
        history.sample(1000.0, 0.5);
        history.sample(1000.05, 0.5);
        assert_eq!(history.len(), 1);
    }
}
