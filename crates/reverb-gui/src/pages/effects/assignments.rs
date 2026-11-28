//! Line × chain patch bay: delay lines run across, "No FX" and each chain run
//! down, and every line column has exactly one lit cell.
use crate::theme::{self, palette};
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, vec2};
use reverb_presets::Settings;

const LABEL_WIDTH: f32 = 120.0;
const CELL: egui::Vec2 = vec2(30.0, 22.0);
const GAP: f32 = 4.0;
const HEADER_HEIGHT: f32 = 16.0;

/// One row of the patch bay: `None` is "No FX", `Some(c)` is chain `c`.
type Row = Option<usize>;

/// New assignment after clicking `row` in a line's column: a lit chain cell
/// toggles back to No FX, any other cell selects that row.
pub(super) fn clicked(current: Row, row: Row) -> Row {
    if row.is_some() && current == row {
        None
    } else {
        row
    }
}

/// Chains holding Wet-FX-only modules cannot run inside the feedback loop.
fn feedback_allowed(settings: &Settings, chain: usize) -> bool {
    !settings.chains.definitions[chain]
        .modules
        .iter()
        .any(|m| m.effect.external_only())
}

fn row_color(row: Row) -> Color32 {
    row.map_or(palette::TEXT_DIM, palette::chain)
}

pub(super) fn draw(
    ui: &mut egui::Ui,
    draft: &mut Settings,
    selected: &mut usize,
    module: &mut usize,
) {
    theme::heading(ui, "Line assignments");
    theme::note(
        ui,
        "Feedback FX per delay line. Click a cell to route the line through that chain; click a lit cell again for No FX.",
    );
    ui.add_space(4.0);
    let lines = draft.network.lines.count();
    let chains = draft.chains.definitions.len();
    egui::ScrollArea::horizontal()
        .id_salt("fx_assignment")
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(GAP, GAP);
            header(ui, draft, lines);
            for row in std::iter::once(None).chain((0..chains).map(Some)) {
                row_ui(ui, draft, row, lines, selected, module);
            }
        });
    if chains == 0 {
        theme::note(
            ui,
            "No chains yet: add one with + Chain above, then route lines here.",
        );
    }
}

fn header(ui: &mut egui::Ui, draft: &Settings, lines: usize) {
    ui.horizontal(|ui| {
        ui.allocate_exact_size(vec2(LABEL_WIDTH, HEADER_HEIGHT), Sense::hover());
        for line in 0..lines {
            let assignment = draft.chains.lines[line];
            let (rect, response) =
                ui.allocate_exact_size(vec2(CELL.x, HEADER_HEIGHT), Sense::hover());
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                format!("D{}", line + 1),
                FontId::proportional(12.0),
                row_color(assignment),
            );
            response.on_hover_text(match assignment {
                Some(c) => format!("D{}: Chain {}", line + 1, c + 1),
                None => format!("D{}: No FX", line + 1),
            });
        }
    });
}

fn row_ui(
    ui: &mut egui::Ui,
    draft: &mut Settings,
    row: Row,
    lines: usize,
    selected: &mut usize,
    module: &mut usize,
) {
    let allowed = row.is_none_or(|c| feedback_allowed(draft, c));
    let is_selected = row == Some(*selected);
    ui.horizontal(|ui| {
        // Highlight band behind the chain selected in the chain panel.
        if is_selected {
            let width = LABEL_WIDTH + lines as f32 * (CELL.x + GAP);
            let band = Rect::from_min_size(ui.cursor().min, vec2(width, CELL.y)).expand(2.0);
            ui.painter()
                .rect_filled(band, 6.0, palette::ACCENT_DARK.gamma_multiply(0.45));
        }
        row_label(ui, draft, row, allowed, is_selected, selected, module);
        for line in 0..lines {
            let current = draft.chains.lines[line];
            let lit = current == row;
            let (rect, response) = ui.allocate_exact_size(
                CELL,
                if allowed {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            paint_cell(ui, rect, row, lit, allowed, response.hovered());
            let name = row.map_or_else(|| "No FX".to_string(), |c| format!("Chain {}", c + 1));
            let tip = match (allowed, lit, row) {
                (false, _, _) => format!(
                    "{name} contains Wet FX-only modules; assign it in Wet FX routing above."
                ),
                (true, true, Some(_)) => format!("D{} → {name}. Click for No FX.", line + 1),
                (true, true, None) => format!("D{}: No FX", line + 1),
                (true, false, Some(_)) => format!("Route D{} through {name}", line + 1),
                (true, false, None) => format!("Remove D{}'s FX", line + 1),
            };
            if response.on_hover_text(tip).clicked() {
                draft.chains.lines[line] = clicked(current, row);
            }
        }
        let all = ui
            .add_enabled(allowed, egui::Button::new("All").small())
            .on_hover_text(match row {
                Some(c) => format!("Route every line through Chain {}", c + 1),
                None => "Remove FX from every line".to_string(),
            });
        if all.clicked() {
            draft.chains.lines[..lines].fill(row);
        }
    });
}

fn row_label(
    ui: &mut egui::Ui,
    draft: &Settings,
    row: Row,
    allowed: bool,
    is_selected: bool,
    selected: &mut usize,
    module: &mut usize,
) {
    let sense = if row.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(LABEL_WIDTH, CELL.y), sense);
    let painter = ui.painter();
    let swatch = rect.left_center() + vec2(6.0, 0.0);
    let text_color = if is_selected {
        palette::TEXT
    } else {
        palette::TEXT_DIM
    };
    match row {
        Some(c) => {
            painter.circle_filled(swatch, 5.0, palette::chain(c));
            let modules = draft.chains.definitions[c].modules.len();
            let detail = if !allowed {
                "Wet FX only".to_string()
            } else if modules == 0 {
                "empty".to_string()
            } else {
                format!("{modules} FX")
            };
            let name = painter.text(
                swatch + vec2(12.0, 0.0),
                Align2::LEFT_CENTER,
                format!("Chain {}", c + 1),
                FontId::proportional(13.0),
                if response.hovered() {
                    palette::TEXT
                } else {
                    text_color
                },
            );
            painter.text(
                name.right_center() + vec2(6.0, 1.0),
                Align2::LEFT_CENTER,
                detail,
                FontId::proportional(10.5),
                palette::TEXT_DIM,
            );
            if response
                .on_hover_text("Select this chain for editing")
                .clicked()
            {
                *selected = c;
                *module = 0;
            }
        }
        None => {
            painter.circle_stroke(swatch, 4.5, Stroke::new(1.5, palette::TEXT_DIM));
            painter.text(
                swatch + vec2(12.0, 0.0),
                Align2::LEFT_CENTER,
                "No FX",
                FontId::proportional(13.0),
                palette::TEXT_DIM,
            );
        }
    }
}

fn paint_cell(ui: &egui::Ui, rect: Rect, row: Row, lit: bool, allowed: bool, hovered: bool) {
    let painter = ui.painter();
    let fade = |c: Color32| if allowed { c } else { c.gamma_multiply(0.35) };
    match (lit, row) {
        (true, Some(c)) => {
            painter.rect_filled(rect, 5.0, fade(palette::chain(c)));
        }
        (true, None) => {
            painter.rect_filled(rect, 5.0, palette::CONTROL);
            painter.circle_stroke(rect.center(), 4.0, Stroke::new(1.5, palette::TEXT_DIM));
        }
        (false, _) => {
            let fill = if hovered && allowed {
                palette::CONTROL_HOVER
            } else {
                palette::FIELD
            };
            painter.rect_filled(rect, 5.0, fill);
            painter.rect_stroke(
                rect,
                5.0,
                Stroke::new(1.0, fade(palette::GRID)),
                StrokeKind::Inside,
            );
            if hovered && allowed {
                // Preview of what a click would light up.
                painter.circle_filled(rect.center(), 3.5, row_color(row).gamma_multiply(0.8));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_engine::chains::ChainDefinition;

    #[test]
    fn clicking_a_lit_chain_cell_clears_and_others_select() {
        assert_eq!(clicked(None, Some(1)), Some(1));
        assert_eq!(clicked(Some(1), Some(1)), None);
        assert_eq!(clicked(Some(0), Some(1)), Some(1));
        assert_eq!(clicked(Some(2), None), None);
        assert_eq!(clicked(None, None), None);
    }

    #[test]
    fn patch_bay_lays_out_one_column_per_line() {
        let ctx = egui::Context::default();
        crate::theme::ensure(&ctx);
        let mut settings = Settings::default();
        for _ in 0..2 {
            settings.chains.definitions.push(ChainDefinition {
                modules: Vec::new(),
                mix: 1.0,
                bypass: false,
            });
        }
        settings.chains.lines[1] = Some(1);
        let lines = settings.network.lines.count();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 600.0))),
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let (mut selected, mut module) = (1, 0);
            let response = ui.scope(|ui| draw(ui, &mut settings, &mut selected, &mut module));
            let grid = LABEL_WIDTH + lines as f32 * (CELL.x + GAP);
            assert!(response.response.rect.width() >= grid);
            // Header + No FX + two chains, plus heading and note.
            assert!(response.response.rect.height() >= HEADER_HEIGHT + 3.0 * CELL.y);
        });
        output.drop_without_applying_deltas();
    }
}
