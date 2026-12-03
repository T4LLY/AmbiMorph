mod editor;
mod meters;
mod parameters;
mod runtime;

use std::sync::Arc;

use nice_plug::prelude::*;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::freeze::{FreezeError, FreezeMode, FreezeSettings};
use reverb_engine::Reverb;
use reverb_engine::live::LiveEdit;
use runtime::{Runtime, Telemetry};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

use editor::ProductEditor;
use parameters::HostParameters;

#[derive(Default)]
struct AmbiMorph {
    params: Arc<HostParameters>,
    engine: Option<Reverb>,
    runtime: Option<Runtime>,
    telemetry: Arc<Telemetry>,
    mono: bool,
    bypass_amount: f32,
    applied_freeze: u32,
    live_edit: LiveEdit,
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
    type Editor = nice_plug_egui::EguiEditor<ProductEditor>;

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.telemetry.clone())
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
        self.runtime = None;
        self.live_edit = LiveEdit::default();
        self.engine = None;
        self.telemetry.rate.store(0, Relaxed);
        // Session-only auditions do not survive activation, as before.
        self.params.graph.clear_session_hybrid();
        let (requested, revision, mix_token) = self.params.graph.snapshot_versioned();
        let (mut settings, wet) = match requested.prepare(spec) {
            Ok(wet) => {
                self.params
                    .graph
                    .commit_prepared_mix(mix_token, requested.mix);
                (requested, wet)
            }
            Err(error) => {
                let previous = self.params.graph.last_good();
                let Ok(wet) = previous.prepare(spec) else {
                    self.params.graph.set_message(error);
                    return false;
                };
                self.params
                    .graph
                    .reject_if_current(revision, &previous, error);
                (previous, wet)
            }
        };
        settings.mix = self.params.graph.mix();
        self.params.graph.accept(&settings);
        let hybrid_active = settings.hybrid.is_some();
        let Ok(mut engine) = Reverb::from_prepared(spec, wet, settings.mix) else {
            return false;
        };
        engine.set_output_gain_db(self.params.output_gain.value());
        engine.set_modulation_depth(self.params.modulation_depth.value());
        engine.reset();
        self.mono = bus == BusLayout::MonoToStereo;
        self.bypass_amount = if self.params.bypass.value() { 1.0 } else { 0.0 };
        self.applied_freeze = 0;
        self.telemetry.freeze_request.store(0, Relaxed);
        self.telemetry.freeze_status.store(0, Relaxed);
        self.telemetry.graph_pending.store(false, Relaxed);
        self.telemetry.hybrid_active.store(hybrid_active, Relaxed);
        self.telemetry.reset_load();
        self.telemetry.meters.reset();
        self.telemetry.transition_stage.store(0, Relaxed);
        self.telemetry.modulation_mask.store(0, Relaxed);
        let Ok(runtime) =
            Runtime::start(spec, self.params.clone(), self.telemetry.clone(), settings)
        else {
            self.params
                .graph
                .set_message("Could not start control worker".into());
            return false;
        };
        self.runtime = Some(runtime);
        self.engine = Some(engine);
        self.telemetry
            .max_block
            .store(spec.max_block_size().min(u32::MAX as usize) as u32, Relaxed);
        self.telemetry.mono.store(self.mono, Relaxed);
        self.telemetry
            .rate
            .store(spec.sample_rate().to_bits(), Relaxed);
        context.set_latency_samples(0);
        true
    }

    fn reset(&mut self) {
        if let Some(engine) = &mut self.engine {
            engine.set_output_gain_db(self.params.output_gain.value());
            engine.set_modulation_depth(self.params.modulation_depth.value());
            engine.reset();
            self.telemetry.meters.reset();
            self.telemetry.transition_stage.store(0, Relaxed);
            self.telemetry.modulation_mask.store(0, Relaxed);
        }
    }

    fn deactivate(&mut self) {
        self.runtime = None;
        self.params.graph.clear_session_hybrid();
        self.live_edit = LiveEdit::default();
        self.engine = None;
        self.telemetry.rate.store(0, Relaxed);
        self.telemetry.hybrid_active.store(false, Relaxed);
    }

    fn process(
        &mut self,
        buffer: &mut Buffer<'_>,
        _aux: &mut AuxiliaryBuffers<'_>,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(engine) = &mut self.engine else {
            return ProcessStatus::Normal;
        };
        let rate = f32::from_bits(self.telemetry.rate.load(Relaxed));
        let start = self.telemetry.measure.load(Relaxed).then(Instant::now);
        let requested = self.telemetry.freeze_request.load(Relaxed);
        if requested != self.applied_freeze {
            // Explicitly experimental Freeze settings; unsupported modes are rejected.
            let target = if self.applied_freeze != 0 {
                0
            } else {
                requested
            };
            let mode = match target {
                1 => FreezeMode::Static,
                2 => FreezeMode::Dynamic,
                _ => FreezeMode::Off,
            };
            match engine.set_freeze(FreezeSettings {
                mode,
                input_blend: 0.0,
                leakage: 0.0,
                evolution: 0.0001,
                max_restore_gain: 1.0,
                transition_samples: (rate * 0.05) as u32,
            }) {
                Ok(()) => {
                    self.applied_freeze = target;
                    self.telemetry.freeze_status.store(target, Relaxed);
                }
                Err(FreezeError::TransitionBusy) => {}
                Err(_) => {
                    self.telemetry.freeze_status.store(3, Relaxed);
                    self.telemetry
                        .freeze_request
                        .store(self.applied_freeze, Relaxed);
                }
            }
        }
        if let Some(runtime) = &mut self.runtime {
            runtime::service_audio(
                &self.params.graph,
                &mut self.live_edit,
                engine,
                &mut runtime.audio,
                (rate * 0.05) as u32,
                requested == 0,
            );
        }
        engine.set_host_tempo(context.transport().tempo.map(|bpm| bpm as f32));
        engine.set_modulation_depth(self.params.modulation_depth.value());
        engine.set_output_gain_db(self.params.output_gain.value());
        let bypass = if self.params.bypass.value() { 1.0 } else { 0.0 };
        let step = 1.0 / (rate * 0.02);
        let mut frames = 0;
        let mut peaks = [0.0_f32; 4];
        if let [left, right] = buffer.as_slice() {
            frames = left.len();
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let dry = [*l, if self.mono { *l } else { *r }]
                    .map(|v| if v.is_finite() { v } else { 0.0 });
                meters::peak_pair(&mut peaks[..2], dry);
                let processed = engine.process_frame(*l, *r);
                self.bypass_amount += (bypass - self.bypass_amount).clamp(-step, step);
                [*l, *r] = std::array::from_fn(|i| {
                    processed[i] * (1.0 - self.bypass_amount) + dry[i] * self.bypass_amount
                });
                meters::peak_pair(&mut peaks[2..], [*l, *r]);
            }
        }
        if frames != 0 {
            self.telemetry.meters.record(peaks, frames, rate);
            let mut mask = 0_u32;
            for (i, value) in engine.modulation_source_values().into_iter().enumerate() {
                if let Some(value) = value {
                    self.telemetry.modulation_values[i].store(value.to_bits(), Relaxed);
                    mask |= 1 << i;
                }
            }
            self.telemetry
                .modulation_mask
                .store(mask, std::sync::atomic::Ordering::Release);
        }
        self.telemetry
            .transition_stage
            .store(engine.transition_stage(), Relaxed);
        self.telemetry
            .modules
            .store(engine.active_modules() as u32, Relaxed);
        self.telemetry
            .memory
            .store(engine.fx_memory_bytes() as u64, Relaxed);
        self.telemetry
            .compensation
            .store(engine.compensation().to_bits(), Relaxed);
        self.telemetry.fault.store(engine.faulted(), Relaxed);
        if let Some(start) = start
            && frames != 0
        {
            let load = (start.elapsed().as_secs_f64() * f64::from(rate) / frames as f64) as f32;
            self.telemetry.record_load(load);
        }
        // A finite tail bound and silence detection have not yet been certified.
        // KeepAlive avoids host suspension during a held or evolving tail.
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for AmbiMorph {
    const VST3_CLASS_ID: [u8; 16] = *b"AmbiMorphReverb1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Reverb];
}

nice_export_vst3!(AmbiMorph);
