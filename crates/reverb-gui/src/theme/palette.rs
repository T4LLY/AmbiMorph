//! Provisional dark palette (design.md §2). Not an approved brand identity.
use egui::Color32;

pub(crate) const BACKGROUND: Color32 = Color32::from_rgb(0x15, 0x18, 0x1C);
pub(crate) const PANEL: Color32 = Color32::from_rgb(0x1F, 0x24, 0x2B);
pub(crate) const CONTROL: Color32 = Color32::from_rgb(0x2C, 0x33, 0x3C);
pub(crate) const CONTROL_HOVER: Color32 = Color32::from_rgb(0x36, 0x3E, 0x49);
pub(crate) const FIELD: Color32 = Color32::from_rgb(0x10, 0x13, 0x18);
pub(crate) const GRID: Color32 = Color32::from_rgb(0x33, 0x3A, 0x44);
pub(crate) const TEXT: Color32 = Color32::from_rgb(0xE4, 0xE8, 0xEC);
pub(crate) const TEXT_DIM: Color32 = Color32::from_rgb(0x9A, 0xA3, 0xAD);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x7F, 0xD1, 0xB9);
pub(crate) const ACCENT_DARK: Color32 = Color32::from_rgb(0x2F, 0x4F, 0x48);
pub(crate) const SECONDARY: Color32 = Color32::from_rgb(0x7A, 0x9B, 0xB0);
pub(crate) const PURPLE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x52);
pub(crate) const WARNING: Color32 = Color32::from_rgb(0xE8, 0xB0, 0x4B);
pub(crate) const ERROR: Color32 = Color32::from_rgb(0xE5, 0x73, 0x73);
pub(crate) const ENVELOPE: Color32 = Color32::from_rgb(0xE8, 0xC0, 0x8A);

/// Identifying colour of FX chain `index`. Eight muted hues that stay apart on
/// the dark panels; larger chain counts cycle (the chain number is always shown).
pub(crate) fn chain(index: usize) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(0x7F, 0xD1, 0xB9), // teal
        Color32::from_rgb(0x7A, 0xA7, 0xE0), // blue
        Color32::from_rgb(0xE0, 0xB3, 0x6E), // amber
        Color32::from_rgb(0xB4, 0x9A, 0xE8), // violet
        Color32::from_rgb(0xE5, 0x8E, 0x73), // coral
        Color32::from_rgb(0xB8, 0xD4, 0x6E), // lime
        Color32::from_rgb(0xE0, 0x8A, 0xB8), // pink
        Color32::from_rgb(0x6E, 0xC6, 0xE0), // cyan
    ];
    COLORS[index % COLORS.len()]
}
