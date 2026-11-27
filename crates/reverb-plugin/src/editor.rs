use nice_plug_egui::baseview::dpi::LogicalSize;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};

pub struct FoundationEditor;

impl NiceEguiApp for FoundationEditor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        reverb_gui::foundation_view(ui);
    }
}

pub fn create() -> Option<EguiEditor<FoundationEditor>> {
    create_egui_editor(
        EguiEditorState::from_size(LogicalSize::new(420.0, 160.0), 1.0),
        RepaintNotifier::new(),
        EguiNiceSettings::default(),
        FoundationEditor,
    )
}
