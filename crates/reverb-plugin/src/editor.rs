use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use nice_plug::context::gui::GuiContext;
use nice_plug::editor::{ResizeHint, SizeConstraints};
use nice_plug_egui::baseview::dpi::LogicalSize;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_gui::{EditorModel, HostParam, HostRequest, Snapshot};

use crate::parameters::HostParameters;
use crate::runtime::Telemetry;

#[cfg(windows)]
mod graphics;

/// Provisional editor size (design.md §2); the host may resize within limits.
const DEFAULT_SIZE: (f32, f32) = (1100.0, 780.0);
const MIN_SIZE: (f32, f32) = (860.0, 600.0);

pub struct ProductEditor {
    params: Arc<HostParameters>,
    telemetry: Arc<Telemetry>,
    model: EditorModel,
    gui: Option<GuiContext>,
}

impl ProductEditor {
    /// Forwards editor gestures to the host so automation records them.
    fn forward(&self, requests: &[HostRequest]) {
        let Some(gui) = &self.gui else { return };
        let setter = gui.param_setter();
        for request in requests {
            match *request {
                HostRequest::Begin(HostParam::OutputGain) => {
                    setter.begin_set_parameter(&self.params.output_gain)
                }
                HostRequest::Begin(HostParam::ModulationDepth) => {
                    setter.begin_set_parameter(&self.params.modulation_depth)
                }
                HostRequest::SetModulationDepth(value) => {
                    setter.set_parameter(&self.params.modulation_depth, value)
                }
                HostRequest::End(HostParam::ModulationDepth) => {
                    setter.end_set_parameter(&self.params.modulation_depth)
                }
                HostRequest::Begin(HostParam::Bypass) => {
                    setter.begin_set_parameter(&self.params.bypass)
                }
                HostRequest::SetOutputGain(db) => {
                    setter.set_parameter(&self.params.output_gain, db)
                }
                HostRequest::SetBypass(on) => setter.set_parameter(&self.params.bypass, on),
                HostRequest::End(HostParam::OutputGain) => {
                    setter.end_set_parameter(&self.params.output_gain)
                }
                HostRequest::End(HostParam::Bypass) => {
                    setter.end_set_parameter(&self.params.bypass)
                }
            }
        }
    }
}

impl NiceEguiApp for ProductEditor {
    fn build(
        &mut self,
        _egui_ctx: egui::Context,
        nice_gui_ctx: GuiContext,
        _frame: &mut Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        self.gui = Some(nice_gui_ctx);
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let rate = f32::from_bits(self.telemetry.rate.load(Relaxed));
        let active = rate > 0.0;
        let block = self.telemetry.max_block.load(Relaxed) as usize;
        let layout = if self.telemetry.mono.load(Relaxed) {
            BusLayout::MonoToStereo
        } else {
            BusLayout::StereoToStereo
        };
        let spec = PrepareSpec::new(
            if active { rate } else { 48_000.0 },
            if active && block > 0 { block } else { 128 },
            layout,
        )
        .or_else(|_| PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo))
        .expect("supported preview specification");
        let settings = self.params.graph.snapshot();
        let message = self.params.graph.message();
        let accepted = self.params.graph.last_good();
        let mask = self
            .telemetry
            .modulation_mask
            .load(std::sync::atomic::Ordering::Acquire);
        let snapshot = Snapshot {
            settings: &settings,
            accepted: &accepted,
            spec,
            active,
            gain: self.params.output_gain.value(),
            modulation_depth: self.params.modulation_depth.value(),
            bypass: self.params.bypass.value(),
            host_control: self.gui.is_some(),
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
            pending: self.telemetry.graph_pending.load(Relaxed) || (active && accepted != settings),
            hybrid_active: self.telemetry.hybrid_active.load(Relaxed),
            freeze_request: self.telemetry.freeze_request.load(Relaxed),
            freeze_status: self.telemetry.freeze_status.load(Relaxed),
            measure: self.telemetry.measure.load(Relaxed),
            levels: self.telemetry.meters.read(),
            transition_stage: self.telemetry.transition_stage.load(Relaxed),
            modulation_values: std::array::from_fn(|i| {
                (mask & (1 << i) != 0)
                    .then(|| f32::from_bits(self.telemetry.modulation_values[i].load(Relaxed)))
            }),
        };
        let actions = self.model.draw(ui, &snapshot);
        if let Some(next) = actions.settings
            && !self.params.graph.compare_replace(&settings, next)
        {
            self.params.graph.set_message(
                "Host settings changed during the edit; the edit was not applied.".into(),
            );
        }
        self.forward(&actions.host);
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
    let resize_hint = ResizeHint {
        can_resize: true,
        can_resize_horizontally: true,
        can_resize_vertically: true,
        size_constraints: SizeConstraints::Logical {
            min_size: Some(LogicalSize::new(MIN_SIZE.0, MIN_SIZE.1)),
            max_size: None,
        },
        ..ResizeHint::NON_RESIZABLE
    };
    let settings = EguiNiceSettings::default()
        .with_tile("AmbiMorph")
        .with_resize_hint(resize_hint);
    #[cfg(windows)]
    let settings = settings.with_graphics_config(graphics::windows_graphics());
    create_egui_editor(
        EguiEditorState::from_size(LogicalSize::new(DEFAULT_SIZE.0, DEFAULT_SIZE.1), 1.0),
        RepaintNotifier::new(),
        settings,
        ProductEditor {
            params,
            telemetry,
            model: EditorModel::default(),
            gui: None,
        },
    )
}
