mod editor;
mod parameters;

use std::sync::Arc;

use nice_plug::prelude::*;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::Reverb;
use reverb_engine::preview::preview_config;
use reverb_parameters::{DelayLines, DiffusionEngine, ScalarId};

use editor::FoundationEditor;
use parameters::HostParameters;

#[derive(Default)]
struct AmbiMorph {
    params: Arc<HostParameters>,
    engine: Option<Reverb>,
}

impl Plugin for AmbiMorph {
    const NAME: &'static str = "AmbiMorph";
    const VENDOR: &'static str = "AmbiMorph";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
    ];
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();
    type Editor = nice_plug_egui::EguiEditor<FoundationEditor>;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create()
    }

    fn activate(
        &mut self,
        layout: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let bus = match (
            layout.main_input_channels.map(NonZeroU32::get),
            layout.main_output_channels.map(NonZeroU32::get),
        ) {
            (Some(1), Some(2)) => BusLayout::MonoToStereo,
            (Some(2), Some(2)) => BusLayout::StereoToStereo,
            _ => return false,
        };
        let Ok(spec) = PrepareSpec::new(config.sample_rate, config.max_buffer_size as usize, bus)
        else {
            return false;
        };
        let Ok(config) = preview_config(spec, DelayLines::default(), DiffusionEngine::default())
        else {
            return false;
        };
        let Some(mix) = ScalarId::Mix.spec().default else {
            return false;
        };
        let Ok(mut engine) = Reverb::prepare(spec, &config, mix) else {
            return false;
        };
        engine.set_output_gain_db(self.params.output_gain.value());
        engine.reset();
        self.engine = Some(engine);
        context.set_latency_samples(0);
        true
    }

    fn reset(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.set_output_gain_db(self.params.output_gain.value());
            engine.reset();
        }
    }

    fn deactivate(&mut self) {
        self.engine = None;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer<'_>,
        _aux: &mut AuxiliaryBuffers<'_>,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(engine) = &mut self.engine else {
            return ProcessStatus::Normal;
        };
        engine.set_output_gain_db(self.params.output_gain.value());
        if let [left, right] = buffer.as_slice() {
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                [*l, *r] = engine.process_frame(*l, *r);
            }
        }
        ProcessStatus::Normal
    }
}

impl Vst3Plugin for AmbiMorph {
    const VST3_CLASS_ID: [u8; 16] = *b"AmbiMorphReverb1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Reverb];
}

nice_export_vst3!(AmbiMorph);
