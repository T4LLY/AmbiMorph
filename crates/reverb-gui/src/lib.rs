/// Temporary connection-test screen, not the final seven-page interface.
pub fn foundation_view(ui: &mut egui::Ui) {
    ui.heading("AmbiMorph");
    ui.label(concat!("Version ", env!("CARGO_PKG_VERSION")));
    ui.label("Phase 2: fixed Matrix / 8-line audition");
    ui.label("Experimental 3 s decay / 30% wet. Full editing is pending.");
}
