//! Editor visuals. Applied once per egui context (the host may recreate it
//! when the editor is reopened).
pub(crate) mod palette;

use egui::{Color32, CornerRadius, Stroke, Visuals};
use palette::*;

/// Applies the editor style when the context does not use it yet.
pub(crate) fn ensure(ctx: &egui::Context) -> bool {
    if ctx.global_style().visuals.panel_fill == PANEL {
        return false;
    }
    let mut visuals = Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = FIELD;
    visuals.faint_bg_color = CONTROL;
    visuals.code_bg_color = FIELD;
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = ERROR;
    visuals.selection.bg_fill = ACCENT_DARK;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    let radius = CornerRadius::same(5);
    for (widget, fill) in [
        (&mut visuals.widgets.noninteractive, PANEL),
        (&mut visuals.widgets.inactive, CONTROL),
        (&mut visuals.widgets.hovered, CONTROL_HOVER),
        (&mut visuals.widgets.active, ACCENT_DARK),
        (&mut visuals.widgets.open, CONTROL_HOVER),
    ] {
        widget.corner_radius = radius;
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
    }
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_DIM);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, GRID);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT);
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 24.0;
    });
    true
}

/// Rounded panel used for page sections.
pub(crate) fn card() -> Card {
    Card(
        egui::Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x2A, 0x30, 0x38)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(12)),
    )
}

/// A page section that always spans the width it is given (the page or its
/// column), so cards line up instead of shrinking to their content.
pub(crate) struct Card(egui::Frame);

impl Card {
    pub(crate) fn show<R>(
        self,
        ui: &mut egui::Ui,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        self.0.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add_contents(ui)
        })
    }
}

/// Section heading inside a card.
pub(crate) fn heading(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).strong().size(16.0).color(TEXT));
}

/// Dim explanatory text.
pub(crate) fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text.into()).small().color(TEXT_DIM));
}

/// Error text with a textual marker so it does not depend on colour alone.
pub(crate) fn error(ui: &mut egui::Ui, text: &str) {
    if !text.is_empty() {
        ui.label(egui::RichText::new(format!("× {text}")).color(ERROR));
    }
}

/// Warning / informational status with a textual marker.
pub(crate) fn warning(ui: &mut egui::Ui, text: &str) {
    if !text.is_empty() {
        ui.label(egui::RichText::new(format!("! {text}")).color(WARNING));
    }
}
