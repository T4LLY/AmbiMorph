//! User-triggered diagnostics on independent DSP instances, not the live callback.
use super::ir_jobs::{IrJob, describe};
use reverb_core::audio::PrepareSpec;
use reverb_core::module::ModuleDefinition;
use reverb_effects::StereoEffect;
use reverb_engine::Reverb;
use reverb_ir::IrAsset;
use reverb_ir::offline::{BandMeasurement, DecayAnalysis, Job, Limits, analyze};
use reverb_presets::Settings;
use std::time::Instant;

pub(crate) const EDGES: [f64; 3] = [250.0, 2000.0, 8000.0];
pub(crate) const BAND_NAMES: [&str; 4] = ["<250 Hz", "250–2000 Hz", "2–8 kHz", ">8 kHz"];

pub(crate) struct Response {
    pub settings: Settings,
    pub spec: PrepareSpec,
    pub depth: f32,
    pub seconds: u32,
    pub bands: Vec<BandMeasurement>,
    pub tail_ratio: Option<f64>,
    pub peak: f32,
    pub energy_ratio: f64,
}

impl Response {
    pub fn matches(&self, settings: &Settings, spec: PrepareSpec, depth: f32) -> bool {
        &self.settings == settings
            && self.spec.sample_rate() == spec.sample_rate()
            && self.spec.layout() == spec.layout()
            && self.spec.max_block_size() == spec.max_block_size()
            && self.depth == depth
    }
}

pub(crate) struct FxCost {
    pub slot: usize,
    pub name: &'static str,
    pub load: f64,
    pub memory: usize,
}

pub(crate) struct FxReport {
    pub settings: Settings,
    pub spec: PrepareSpec,
    pub chain: usize,
    pub costs: Vec<FxCost>,
}

pub(crate) struct Diagnostics {
    pub seconds: u32,
    pub response: Option<Response>,
    pub fx: Option<FxReport>,
    pub response_job: Option<IrJob<Response>>,
    pub fx_job: Option<IrJob<FxReport>>,
    pub response_error: String,
    pub fx_error: String,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            seconds: 10,
            response: None,
            fx: None,
            response_job: None,
            fx_job: None,
            response_error: String::new(),
            fx_error: String::new(),
        }
    }
}

impl Diagnostics {
    pub fn busy(&self) -> bool {
        self.response_job.is_some() || self.fx_job.is_some()
    }

    pub fn poll(&mut self) {
        collect(
            &mut self.response_job,
            &mut self.response,
            &mut self.response_error,
        );
        collect(&mut self.fx_job, &mut self.fx, &mut self.fx_error);
    }

    pub fn start_response(&mut self, settings: Settings, spec: PrepareSpec, depth: f32) {
        if self.busy() {
            return;
        }
        let seconds = self.seconds;
        let frames = (spec.sample_rate() * seconds as f32).round() as usize;
        let limits = Limits {
            max_frames: frames,
            max_work: frames as u64 * 64 + 100,
        };
        self.response_error.clear();
        match IrJob::spawn("Wet response", limits, move |job| {
            response(settings, spec, depth, seconds, job)
        }) {
            Ok(job) => self.response_job = Some(job),
            Err(error) => self.response_error = error,
        }
    }

    pub fn start_fx(&mut self, settings: Settings, spec: PrepareSpec, chain: usize) {
        if self.busy() {
            return;
        }
        let frames = spec.sample_rate().round() as usize;
        let limits = Limits {
            max_frames: frames,
            max_work: frames as u64 * 64,
        };
        self.fx_error.clear();
        match IrJob::spawn("Isolated FX benchmark", limits, move |job| {
            fx_cost(settings, spec, chain, job)
        }) {
            Ok(job) => self.fx_job = Some(job),
            Err(error) => self.fx_error = error,
        }
    }
}

fn collect<T>(pending: &mut Option<IrJob<T>>, result: &mut Option<T>, error: &mut String) {
    let Some(job) = pending.as_ref() else {
        return;
    };
    let Some(outcome) = job.poll() else {
        return;
    };
    if job.cancelled() {
        *error = "Cancelled; previous result retained".into();
    } else {
        match outcome {
            Ok(value) => {
                *result = Some(value);
                error.clear();
            }
            Err(message) => *error = message,
        }
    }
    *pending = None;
}

fn response(
    settings: Settings,
    spec: PrepareSpec,
    depth: f32,
    seconds: u32,
    job: &mut Job<'_>,
) -> Result<Response, String> {
    let frames = (spec.sample_rate() * seconds as f32).round() as usize;
    job.frames(frames, 2).map_err(describe)?;
    let mut engine =
        Reverb::from_prepared(spec, settings.prepare(spec)?, 100.0).map_err(describe)?;
    engine.set_modulation_depth(depth);
    engine.reset();
    let mut channels = vec![Vec::with_capacity(frames), Vec::with_capacity(frames)];
    let mut total = 0.0_f64;
    let mut tail = 0.0_f64;
    let mut peak = 0.0_f32;
    for i in 0..frames {
        if i % 256 == 0 {
            job.step((frames - i).min(256) as u64).map_err(describe)?;
        }
        let input = if i == 0 { 1.0 } else { 0.0 };
        let output = engine.process_frame(input, input);
        for (channel, sample) in channels.iter_mut().zip(output) {
            channel.push(sample);
        }
        peak = peak.max(output[0].abs()).max(output[1].abs());
        let energy = output.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        total += energy;
        if i >= frames.saturating_sub(spec.sample_rate() as usize / 10) {
            tail += energy;
        }
    }
    if engine.faulted() {
        return Err("DSP fault during response measurement".into());
    }
    let asset = IrAsset::from_channels(spec.sample_rate().round() as u32, channels, frames)
        .map_err(describe)?;
    let bands = analyze(
        &asset,
        &EDGES,
        DecayAnalysis {
            upper_db: -5.0,
            lower_db: -25.0,
            min_points: 32,
            min_r_squared: 0.9,
        },
        job,
    )
    .map_err(describe)?;
    Ok(Response {
        settings,
        spec,
        depth,
        seconds,
        bands,
        tail_ratio: (total > 0.0).then(|| tail / total),
        peak,
        energy_ratio: total / 2.0,
    })
}

fn fx_cost(
    settings: Settings,
    spec: PrepareSpec,
    chain: usize,
    job: &mut Job<'_>,
) -> Result<FxReport, String> {
    let definition = settings
        .chains
        .definitions
        .get(chain)
        .ok_or("No selected FX chain")?;
    let frames = spec.sample_rate().round() as usize;
    let mut costs = Vec::new();
    let input: Vec<_> = (0..frames)
        .map(|i| {
            let t = i as f32 / spec.sample_rate();
            [
                0.2 * (t * 997.0 * std::f32::consts::TAU).sin(),
                0.2 * (t * 733.0 * std::f32::consts::TAU).sin(),
            ]
        })
        .collect();
    for (slot, module) in definition.modules.iter().enumerate() {
        job.step(1).map_err(describe)?;
        let mut effect = StereoEffect::prepare(&module.effect, spec).map_err(describe)?;
        let memory = effect.info().memory_bytes;
        // Precomputed deterministic signal; warmup is not timed.
        for chunk in input[..frames / 4].chunks(256) {
            job.step(chunk.len() as u64).map_err(describe)?;
            for &x in chunk {
                std::hint::black_box(effect.process(x));
            }
        }
        let mut elapsed = 0.0;
        for chunk in input.chunks(256) {
            job.step(chunk.len() as u64).map_err(describe)?;
            let start = Instant::now();
            for &x in chunk {
                std::hint::black_box(effect.process(x));
            }
            elapsed += start.elapsed().as_secs_f64();
        }
        costs.push(FxCost {
            slot,
            name: module.effect.id(),
            load: elapsed * f64::from(spec.sample_rate()) / frames as f64,
            memory,
        });
    }
    Ok(FxReport {
        settings,
        spec,
        chain,
        costs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;
    use reverb_ir::offline::JobControl;

    #[test]
    fn response_is_independent_and_has_four_bands() {
        let settings = Settings::default();
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        let control = JobControl::default();
        let mut job = Job::new(
            Limits {
                max_frames: 48_000,
                max_work: 4_000_000,
            },
            &control,
        );
        let report = response(settings.clone(), spec, 100.0, 1, &mut job).unwrap();
        assert_eq!(report.bands.len(), 4);
        assert!(report.matches(&settings, spec, 100.0));
        assert!(!report.matches(&settings, spec, 50.0));
        assert_eq!(settings, Settings::default());
    }
}
