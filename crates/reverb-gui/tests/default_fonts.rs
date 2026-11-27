#[test]
fn default_font_families_have_embedded_fonts() {
    let fonts = egui::FontDefinitions::default();
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let names = fonts.families.get(&family).expect("default font family");
        assert!(!names.is_empty(), "missing fonts for {family:?}");
        assert!(names.iter().all(|name| fonts.font_data.contains_key(name)));
    }
}
