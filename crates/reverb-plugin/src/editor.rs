use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use nice_plug_egui::baseview::dpi::LogicalSize;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_gui::{EditorModel, Snapshot};

use crate::parameters::HostParameters;
use crate::runtime::Telemetry;

pub struct ProductEditor {
    params: Arc<HostParameters>,
    telemetry: Arc<Telemetry>,
    model: EditorModel,
}

impl NiceEguiApp for ProductEditor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let rate = f32::from_bits(self.telemetry.rate.load(Relaxed));
        let active = rate > 0.0;
        let spec = PrepareSpec::new(
            if active { rate } else { 48_000.0 },
            128,
            BusLayout::StereoToStereo,
        )
        .expect("supported rate");
        let settings = self.params.graph.snapshot();
        let message = self.params.graph.message();
        let snapshot = Snapshot {
            settings: &settings,
            spec,
            active,
            gain: self.params.output_gain.value(),
            bypass: self.params.bypass.value(),
            message: &message,
            load: f32::from_bits(self.telemetry.load.load(Relaxed)),
            peak: f32::from_bits(self.telemetry.peak.load(Relaxed)),
            mean: f32::from_bits(self.telemetry.mean.load(Relaxed)),
            p99: f32::from_bits(self.telemetry.p99.load(Relaxed)),
            overloads: self.telemetry.overloads.load(Relaxed),
            modules: self.telemetry.modules.load(Relaxed),
            chain_bytes: self.telemetry.memory.load(Relaxed),
            compensation: f32::from_bits(self.telemetry.compensation.load(Relaxed)),
            fault: self.telemetry.fault.load(Relaxed),
            pending: self.telemetry.graph_pending.load(Relaxed),
            freeze_request: self.telemetry.freeze_request.load(Relaxed),
            freeze_status: self.telemetry.freeze_status.load(Relaxed),
            measure: self.telemetry.measure.load(Relaxed),
        };
        let actions = self.model.draw(ui, &snapshot);
        if let Some(next) = actions.settings
            && !self.params.graph.compare_replace(&settings, next)
        {
            self.params.graph.set_message(
                "Host settings changed during the edit; the edit was not applied.".into(),
            );
        }
        if actions.freeze != snapshot.freeze_request {
            self.telemetry.freeze_request.store(actions.freeze, Relaxed);
        }
        self.telemetry.measure.store(actions.measure, Relaxed);
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

pub fn create(
    params: Arc<HostParameters>,
    telemetry: Arc<Telemetry>,
) -> Option<EguiEditor<ProductEditor>> {
    create_egui_editor(
        EguiEditorState::from_size(LogicalSize::new(900.0, 700.0), 1.0),
        RepaintNotifier::new(),
        EguiNiceSettings::default(),
        ProductEditor {
            params,
            telemetry,
            model: EditorModel::default(),
        },
    )
}
