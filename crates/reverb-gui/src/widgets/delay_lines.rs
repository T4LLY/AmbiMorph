//! Delay-line length distribution with selection, lock and FX state.
use crate::theme::palette;
use egui::{Align2, FontId, Rect, Sense, pos2, vec2};

pub(crate) struct LineView {
    pub ms: Option<f32>,
    pub samples: Option<usize>,
    pub manual: bool,
    pub locked: bool,
    pub chain: Option<usize>,
}

/// Returns the clicked line and whether Ctrl/Cmd was held.
pub(crate) fn show(
    ui: &mut egui::Ui,
    lines: &[LineView],
    selected: &[usize],
    max_ms: f32,
) -> Option<(usize, bool)> {
    let row = if lines.len() > 8 { 18.0 } else { 24.0 };
    let width = ui.available_width().max(1.0);
    let mut clicked = None;
    for (i, line) in lines.iter().enumerate() {
        let (rect, response) = ui.allocate_exact_size(vec2(width, row), Sense::click());
        let painter = ui.painter_at(rect);
        let is_selected = selected.contains(&i);
        painter.rect_filled(
            rect.shrink2(vec2(0.0, 2.0)),
            5.0,
            if is_selected {
                palette::ACCENT_DARK
            } else {
                palette::CONTROL
            },
        );
        let font = FontId::proportional(12.0);
        painter.text(
            rect.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            format!("{}D{}", if is_selected { "› " } else { "" }, i + 1),
            font.clone(),
            palette::TEXT,
        );
        let compact = width < 360.0;
        let reserved = if compact { 142.0 } else { 220.0 };
        let bar = Rect::from_min_max(
            pos2(rect.left() + 44.0, rect.center().y - 4.0),
            pos2(
                (rect.right() - reserved).max(rect.left() + 44.0),
                rect.center().y + 4.0,
            ),
        );
        if bar.width() > 10.0 {
            painter.rect_filled(bar, 3.0, palette::FIELD);
            if let Some(ms) = line.ms {
                let t = (ms / max_ms.max(1.0)).clamp(0.0, 1.0);
                let fill =
                    Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * t, bar.max.y));
                painter.rect_filled(
                    fill,
                    3.0,
                    if is_selected {
                        palette::ACCENT
                    } else {
                        palette::SECONDARY
                    },
                );
            }
        }
        let state = match (line.locked, line.manual) {
            (true, _) => "Lock",
            (false, true) => "Man",
            (false, false) => "Auto",
        };
        let fx = line
            .chain
            .map_or_else(|| "No FX".to_string(), |c| format!("FX {}", c + 1));
        let length = match (line.ms, line.samples) {
            (Some(ms), Some(s)) if !compact => format!("{ms:.1} ms · {s} smp"),
            (Some(ms), None) => format!("{ms:.1} ms"),
            _ => "invalid".to_string(),
        };
        painter.text(
            rect.right_center() - vec2(8.0, 0.0),
            Align2::RIGHT_CENTER,
            format!("{length}  {state}  {fx}"),
            font,
            palette::TEXT_DIM,
        );
        let response = response.on_hover_text(format!(
            "D{}: {} / {} / {} / {}\nClick to select, Ctrl+click to add to the selection.\nAuto = generated, Man = manual, Lock = kept on regeneration",
            i + 1, length, line.samples.map_or_else(|| "— samples".into(), |n| format!("{n} samples")), state, fx,
        ));
        if response.clicked() {
            clicked = Some((i, ui.input(|i| i.modifiers.command)));
        }
    }
    clicked
}
