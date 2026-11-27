/// Temporary connection-test screen, not the final seven-page interface.
pub fn foundation_view(ui: &mut egui::Ui) {
    ui.heading("AmbiMorph");
    ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
    ui.label("Phase 1: dry signal / host connection test");
    ui.label("Reverb DSP is not implemented yet.");
}
