//! Direct editing of the Spectral Decay target curve (design.md §5).
//!
//! The curve is drawn from `DecayCurve::target_seconds`; no separate GUI
//! approximation exists. Handles sit at (frequency, seconds × ratio).
use crate::theme::palette;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};
use reverb_core::decay::{DecayCurve, DecayPoint, Shape};
use reverb_parameters::MAX_DECAY_POINTS;

pub(crate) const F_MIN: f32 = 20.0;
pub(crate) const F_MAX: f32 = 20_000.0;
pub(crate) const S_MIN: f32 = 0.1;
pub(crate) const S_MAX: f32 = 120.0;
const RATIO: std::ops::RangeInclusive<f32> = 0.01..=10.0;
const Q: std::ops::RangeInclusive<f32> = 0.1..=20.0;

/// Maps between graph coordinates and values on logarithmic axes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Axes {
    pub rect: Rect,
}

impl Axes {
    pub fn x(self, hz: f32) -> f32 {
        let t = (hz.max(F_MIN) / F_MIN).ln() / (F_MAX / F_MIN).ln();
        self.rect.left() + t.clamp(0.0, 1.0) * self.rect.width()
    }
    pub fn hz(self, x: f32) -> f32 {
        let t = ((x - self.rect.left()) / self.rect.width()).clamp(0.0, 1.0);
        F_MIN * (F_MAX / F_MIN).powf(t)
    }
    pub fn y(self, seconds: f32) -> f32 {
        let t = (seconds.max(S_MIN) / S_MIN).ln() / (S_MAX / S_MIN).ln();
        self.rect.bottom() - t.clamp(0.0, 1.0) * self.rect.height()
    }
    pub fn seconds(self, y: f32) -> f32 {
        let t = ((self.rect.bottom() - y) / self.rect.height()).clamp(0.0, 1.0);
        S_MIN * (S_MAX / S_MIN).powf(t)
    }
}

/// Highest editable frequency for the current sample rate.
pub(crate) fn max_hz(rate: f32) -> f32 {
    F_MAX.min(rate * 0.5 - 1.0)
}

/// Converts a pointer position into a clamped point frequency and ratio.
pub(crate) fn point_at(axes: Axes, pos: Pos2, base_seconds: f32, rate: f32) -> (f32, f32) {
    let hz = axes.hz(pos.x).clamp(F_MIN, max_hz(rate));
    let ratio = (axes.seconds(pos.y) / base_seconds.max(S_MIN)).clamp(*RATIO.start(), *RATIO.end());
    (hz, ratio)
}

pub(crate) fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Bell => "Bell",
        Shape::LowShelf => "Low shelf",
        Shape::HighShelf => "High shelf",
    }
}

/// Draws the editor and applies edits. Returns true when the curve changed.
pub(crate) fn show(
    ui: &mut egui::Ui,
    curve: &mut DecayCurve,
    rate: f32,
    selected: &mut Option<usize>,
    height: f32,
    measured: Option<&[reverb_ir::offline::BandMeasurement]>,
) -> bool {
    let before = curve.clone();
    let width = ui.available_width().max(240.0);
    let (outer, background) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let rect = Rect::from_min_max(outer.min + vec2(44.0, 10.0), outer.max - vec2(12.0, 26.0));
    let axes = Axes { rect };
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 6.0, palette::FIELD);
    paint_grid(&painter, axes);

    // Curve from the DSP-side interpretation.
    let mut line = Vec::with_capacity(241);
    for i in 0..=240 {
        let hz = F_MIN * (F_MAX / F_MIN).powf(i as f32 / 240.0);
        if let Some(seconds) = curve.target_seconds(rate, hz) {
            line.push(pos2(axes.x(hz), axes.y(seconds)));
        }
    }
    if line.len() > 1 {
        for pair in line.windows(2) {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pair[0],
                    pair[1],
                    pos2(pair[1].x, rect.bottom()),
                    pos2(pair[0].x, rect.bottom()),
                ],
                Color32::from_rgba_unmultiplied(0x7F, 0xD1, 0xB9, 28),
                Stroke::NONE,
            ));
        }
        painter.add(egui::Shape::line(line, Stroke::new(2.0, palette::ACCENT)));
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "Curve is not valid at the current sample rate",
            FontId::proportional(13.0),
            palette::ERROR,
        );
    }

    if let Some(bands) = measured {
        let bounds = [F_MIN, 250.0, 2000.0, 8000.0, max_hz(rate)];
        for (band, edge) in bands.iter().zip(bounds.windows(2)) {
            if let Some(seconds) = band
                .rt60_seconds
                .filter(|s| (f64::from(S_MIN)..=f64::from(S_MAX)).contains(s))
            {
                let y = axes.y(seconds as f32);
                painter.line_segment(
                    [pos2(axes.x(edge[0]), y), pos2(axes.x(edge[1]), y)],
                    Stroke::new(3.0, palette::SECONDARY),
                );
            }
        }
    }

    // Handles are registered after the background so they win hit tests.
    let mut remove = None;
    let base = curve.seconds;
    for (i, point) in curve.points.iter_mut().enumerate() {
        let target = (base * point.ratio).clamp(S_MIN, S_MAX);
        let center = pos2(axes.x(point.frequency), axes.y(target));
        let id = background.id.with(("decay_point", i));
        let response = ui.interact(
            Rect::from_center_size(center, vec2(16.0, 16.0)),
            id,
            Sense::click_and_drag(),
        );
        if response.drag_started() || response.clicked() {
            *selected = Some(i);
        }
        if response.dragged()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let (hz, ratio) = point_at(axes, pos, base, rate);
            point.frequency = hz;
            point.ratio = ratio;
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                point.q = (point.q * (scroll * 0.004).exp()).clamp(*Q.start(), *Q.end());
                ui.input_mut(|i| i.smooth_scroll_delta.y = 0.0);
                *selected = Some(i);
            }
        }
        let response = response.on_hover_text(format!(
            "Point {}: {} {:.0} Hz\nTarget {:.2} s (ratio {:.2}) · Q {:.2}{}\nDrag: frequency / decay · Wheel: Q · Right-click: menu",
            i + 1,
            shape_name(point.shape),
            point.frequency,
            base * point.ratio,
            point.ratio,
            point.q,
            if point.bypass { " · bypassed" } else { "" }
        ));
        response.context_menu(|ui| {
            for shape in [Shape::Bell, Shape::LowShelf, Shape::HighShelf] {
                if ui.radio(point.shape == shape, shape_name(shape)).clicked() {
                    point.shape = shape;
                    ui.close();
                }
            }
            ui.checkbox(&mut point.bypass, "Bypass");
            if ui.button("Delete point").clicked() {
                remove = Some(i);
                ui.close();
            }
        });
        let is_selected = *selected == Some(i);
        let color = if point.bypass {
            palette::TEXT_DIM
        } else {
            palette::ACCENT
        };
        if is_selected {
            painter.circle_filled(center, 6.5, color);
        } else {
            painter.circle_filled(center, 6.0, palette::FIELD);
            painter.circle_stroke(center, 6.0, Stroke::new(2.0, color));
        }
        painter.text(
            center - vec2(0.0, 12.0),
            Align2::CENTER_BOTTOM,
            if point.bypass {
                format!("{}·off", i + 1)
            } else {
                (i + 1).to_string()
            },
            FontId::proportional(12.0),
            palette::TEXT,
        );
    }
    if let Some(i) = remove {
        curve.points.remove(i);
        *selected = None;
    }
    if background.double_clicked()
        && let Some(pos) = background.interact_pointer_pos()
        && rect.contains(pos)
    {
        if curve.points.len() < MAX_DECAY_POINTS {
            let (frequency, ratio) = point_at(axes, pos, base, rate);
            curve.points.push(DecayPoint {
                shape: Shape::Bell,
                frequency,
                ratio,
                q: 0.707,
                bypass: false,
            });
            *selected = Some(curve.points.len() - 1);
        } else {
            *selected = None;
        }
    }
    background.on_hover_text("Double-click to add a point (max 8)");
    *curve != before
}

fn paint_grid(painter: &egui::Painter, axes: Axes) {
    let rect = axes.rect;
    let font = FontId::proportional(11.0);
    for hz in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0,
    ] {
        let x = axes.x(hz);
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0, palette::GRID),
        );
        let label = if hz >= 1000.0 {
            format!("{}k", hz / 1000.0)
        } else {
            format!("{hz}")
        };
        painter.text(
            pos2(x, rect.bottom() + 4.0),
            Align2::CENTER_TOP,
            label,
            font.clone(),
            palette::TEXT_DIM,
        );
    }
    for seconds in [0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 120.0] {
        let y = axes.y(seconds);
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0, palette::GRID),
        );
        painter.text(
            pos2(rect.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            format!("{seconds} s"),
            font.clone(),
            palette::TEXT_DIM,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axes() -> Axes {
        Axes {
            rect: Rect::from_min_size(pos2(10.0, 20.0), vec2(600.0, 200.0)),
        }
    }

    #[test]
    fn axes_round_trip() {
        let axes = axes();
        for hz in [20.0, 270.0, 1000.0, 20_000.0] {
            assert!((axes.hz(axes.x(hz)) - hz).abs() / hz < 1e-3);
        }
        for s in [0.1, 1.5, 3.0, 120.0] {
            assert!((axes.seconds(axes.y(s)) - s).abs() / s < 1e-3);
        }
    }

    #[test]
    fn pointer_mapping_respects_ranges_and_nyquist() {
        let axes = axes();
        let (hz, ratio) = point_at(axes, pos2(10_000.0, -1000.0), 3.0, 44_100.0);
        assert_eq!(hz, F_MAX);
        assert_eq!(ratio, 10.0);
        let (hz, ratio) = point_at(axes, pos2(-50.0, 5000.0), 3.0, 48_000.0);
        assert_eq!(hz, F_MIN);
        assert!((ratio - S_MIN / 3.0).abs() < 1e-6);
        // The handle position of a point maps back to its own values.
        let y = axes.y(3.0 * 0.5);
        let (hz, ratio) = point_at(axes, pos2(axes.x(270.0), y), 3.0, 48_000.0);
        assert!((hz - 270.0).abs() < 0.5 && (ratio - 0.5).abs() < 1e-3);
    }
}
