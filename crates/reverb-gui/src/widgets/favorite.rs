//! Favourite toggle drawn as a star. The bundled fonts have no star glyph,
//! so the star is painted instead of written as text.
use crate::theme::palette;
use egui::{Pos2, Sense, Shape, Stroke, pos2, vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

/// A clickable star: filled when `on`, outlined otherwise.
pub(crate) fn toggle(ui: &mut egui::Ui, on: bool) -> egui::Response {
    let side = ui.spacing().interact_size.y;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    if ui.is_rect_visible(rect) {
        let color = if on {
            palette::WARNING
        } else if response.hovered() {
            palette::TEXT
        } else {
            palette::TEXT_DIM
        };
        let outer = side * 0.36;
        let points = star(rect.center(), outer, outer * 0.42);
        let painter = ui.painter();
        if on {
            // The star is concave: fill its centre and the five spikes separately.
            let inner: Vec<Pos2> = points.iter().skip(1).step_by(2).copied().collect();
            painter.add(Shape::convex_polygon(inner, color, Stroke::NONE));
            for k in 0..5 {
                let tip = 2 * k;
                painter.add(Shape::convex_polygon(
                    vec![points[(tip + 9) % 10], points[tip], points[tip + 1]],
                    color,
                    Stroke::NONE,
                ));
            }
        } else {
            painter.add(Shape::closed_line(points.to_vec(), Stroke::new(1.2, color)));
        }
    }
    response.on_hover_text(if on {
        "Remove from favorites"
    } else {
        "Add to favorites"
    })
}

/// Ten points alternating outer tip / inner corner, starting at the top tip.
fn star(center: Pos2, outer: f32, inner: f32) -> [Pos2; 10] {
    std::array::from_fn(|i| {
        let radius = if i % 2 == 0 { outer } else { inner };
        let angle = -FRAC_PI_2 + i as f32 * TAU / 10.0;
        pos2(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::star;

    #[test]
    fn star_starts_at_the_top_and_alternates_radii() {
        let points = star(egui::pos2(0.0, 0.0), 10.0, 4.0);
        assert!((points[0].y + 10.0).abs() < 1e-4 && points[0].x.abs() < 1e-4);
        for (i, p) in points.iter().enumerate() {
            let radius = p.to_vec2().length();
            let expected = if i % 2 == 0 { 10.0 } else { 4.0 };
            assert!((radius - expected).abs() < 1e-4);
        }
    }
}
