//! Auxiliary XY control for a line's L/R coefficients (-1..1 each).
//! The numeric fields remain the precise editor; this is not a pan law.
use crate::theme::palette;
use egui::{Align2, FontId, Pos2, Rect, Sense, Stroke, pos2, vec2};

pub(crate) fn to_pos(rect: Rect, value: [f32; 2]) -> Pos2 {
    pos2(
        rect.center().x + value[0].clamp(-1.0, 1.0) * rect.width() * 0.5,
        rect.center().y - value[1].clamp(-1.0, 1.0) * rect.height() * 0.5,
    )
}

pub(crate) fn from_pos(rect: Rect, pos: Pos2) -> [f32; 2] {
    let round = |v: f32| (v * 100.0).round() / 100.0;
    [
        round(((pos.x - rect.center().x) / (rect.width() * 0.5)).clamp(-1.0, 1.0)),
        round(((rect.center().y - pos.y) / (rect.height() * 0.5)).clamp(-1.0, 1.0)),
    ]
}

pub(crate) fn show(ui: &mut egui::Ui, id: &str, value: &mut [f32; 2], size: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, palette::FIELD);
    painter.line_segment(
        [
            pos2(rect.center().x, rect.top()),
            pos2(rect.center().x, rect.bottom()),
        ],
        Stroke::new(1.0, palette::GRID),
    );
    painter.line_segment(
        [
            pos2(rect.left(), rect.center().y),
            pos2(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, palette::GRID),
    );
    let font = FontId::proportional(10.0);
    painter.text(
        rect.right_center() - vec2(4.0, 8.0),
        Align2::RIGHT_BOTTOM,
        "L+",
        font.clone(),
        palette::TEXT_DIM,
    );
    painter.text(
        rect.center_top() + vec2(6.0, 4.0),
        Align2::LEFT_TOP,
        "R+",
        font.clone(),
        palette::TEXT_DIM,
    );
    painter.text(
        rect.left_top() + vec2(4.0, 4.0),
        Align2::LEFT_TOP,
        id,
        font,
        palette::TEXT_DIM,
    );
    let mut changed = false;
    if (response.dragged() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let next = from_pos(rect, pos);
        changed = next != *value;
        *value = next;
    }
    painter.circle_filled(to_pos(rect, *value), 5.0, palette::ACCENT);
    response.on_hover_text(format!(
        "{id}: L {:.2} / R {:.2}\nHorizontal = L coefficient, vertical = R coefficient",
        value[0], value[1]
    ));
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_round_trip_and_clamp() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        for v in [[0.7, 0.3], [-1.0, 1.0], [0.0, -0.5]] {
            assert_eq!(from_pos(rect, to_pos(rect, v)), v);
        }
        assert_eq!(from_pos(rect, pos2(500.0, -500.0)), [1.0, 1.0]);
    }
}
