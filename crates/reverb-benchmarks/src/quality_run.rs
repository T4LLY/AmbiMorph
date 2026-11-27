use reverb_benchmarks::quality::measure;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_effects::{HIGH_COST, LIGHTWEIGHT, StereoEffect, TEXTURE_IDS, trial_effect};
use reverb_engine::{Reverb, preview::preview_config, profiling::BlockProfiler};
use reverb_parameters::{DelayLines, DiffusionEngine};
use reverb_presets::{AUDITION_NAMES, audition};

const RATE: u32 = 48_000;
const BLOCK: usize = 128;
const AMPLITUDE: f32 = 0.25;

fn report(name: &str, frames: usize, burst: bool, mut process: impl FnMut([f32; 2]) -> [f32; 2]) {
    let mut response = vec![[0.0; 2]; frames];
    let mut profile = BlockProfiler::<8192>::default();
    profile.enable(true);
    // Prepare the stimulus and compute measurement statistics outside the
    // timed loop, so only processing and buffer reads/writes are profiled.
    let input = (0..frames)
        .map(|index| {
            if burst && index < RATE as usize / 2 {
                let t = index as f32 / RATE as f32;
                AMPLITUDE / 3.0
                    * [220.0, 730.0, 3100.0]
                        .iter()
                        .map(|&hz| (std::f32::consts::TAU * hz * t).sin())
                        .sum::<f32>()
            } else if !burst && index == 0 {
                AMPLITUDE
            } else {
                0.0
            }
        })
        .collect::<Vec<_>>();
    for (chunk, source) in response.chunks_mut(BLOCK).zip(input.chunks(BLOCK)) {
        let start = profile.begin();
        for (frame, &x) in chunk.iter_mut().zip(source) {
            *frame = process([x, x]);
        }
        profile.end(start, chunk.len(), RATE as f32);
    }
    let input_energy = input
        .iter()
        .map(|&x| 2.0 * f64::from(x).powi(2))
        .sum::<f64>();
    let difference_energy = response
        .iter()
        .zip(&input)
        .map(|(frame, &x)| {
            frame
                .iter()
                .map(|&y| (f64::from(y) - f64::from(x)).powi(2))
                .sum::<f64>()
        })
        .sum::<f64>();
    let load = profile.summary();
    let Some(m) = measure(&response, RATE) else {
        println!("{name}\tINVALID response");
        return;
    };
    let stimulus = if burst { "tone_burst" } else { "impulse" };
    println!(
        "{name}\t{stimulus}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:.3}\t{:.3}\t{:.3}\t{}",
        frames,
        m.peak,
        m.energy / input_energy,
        difference_energy / input_energy,
        m.correlation,
        m.mono_energy_ratio,
        m.echo_density,
        m.half_energy_seconds,
        m.last_100ms_energy_ratio,
        (!burst).then_some(&m.decay),
        m.flatness,
        m.spectral_peaks_hz,
        load.mean * 100.0,
        load.peak * 100.0,
        load.p99 * 100.0,
        load.overloads
    );
}

pub(super) fn run() {
    let spec = PrepareSpec::new(RATE as f32, BLOCK, BusLayout::StereoToStereo).unwrap();
    println!(
        "# Offline trial only; rate={RATE}, block={BLOCK}, input=[{AMPLITUDE},{AMPLITUDE}] at t=0, reset state, seed=42 for preset networks, 100% wet. FX additionally use a 0.5s 220/730/3100Hz tone burst with peak bound 0.25, reset between runs. Difference ratio is unaligned, not perceptual audibility. Time-varying and nonlinear responses are not LTI IRs."
    );
    println!(
        "# Decay bands: <250, 250-2000, 2000-8000, >8000 Hz; -5/-25 dB fits, R2>=0.9; finite truncation biases estimates. CPU measurements cover the full render. Spectral peaks are not modal estimates."
    );
    println!(
        "name\tstimulus\tframes\tpeak\tenergy_ratio\tdifference_ratio_unaligned\tcorrelation\tmono_ratio\techo_density\thalf_energy_s\tlast_100ms_ratio\tband_decay\tflatness\tpeaks_hz\tcpu_mean_pct\tcpu_peak_pct\tcpu_p99_pct\toverloads"
    );
    for lines in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
        for diffusion in [
            DiffusionEngine::Matrix,
            DiffusionEngine::AllPass,
            DiffusionEngine::Scattering,
        ] {
            let config = preview_config(spec, lines, diffusion).expect("preview configuration");
            let mut engine = Reverb::prepare(spec, &config, 100.0).expect("preview engine");
            report(
                &format!("FDN/{lines:?}/{diffusion:?}"),
                RATE as usize * 12,
                false,
                |[l, r]| engine.process_frame(l, r),
            );
            if engine.faulted() {
                println!("# FDN fault {lines:?}/{diffusion:?}");
            }
        }
    }
    for &id in LIGHTWEIGHT.iter().chain(HIGH_COST).chain(TEXTURE_IDS) {
        let effect = trial_effect(id).expect("catalog entry");
        match StereoEffect::prepare(&effect, spec) {
            Ok(mut processor) => {
                report(id, RATE as usize * 6, false, |x| processor.process(x));
                processor.reset();
                report(id, RATE as usize * 6, true, |x| processor.process(x));
            }
            Err(error) => println!("{id}\tPREPARE ERROR {error:?}"),
        }
    }
    for (index, name) in AUDITION_NAMES.iter().enumerate() {
        let settings = audition(index).expect("audition candidate");
        match settings
            .prepare(spec)
            .and_then(|wet| Reverb::from_prepared(spec, wet, 100.0).map_err(|e| format!("{e:?}")))
        {
            Ok(mut engine) => {
                report(name, RATE as usize * 12, false, |[l, r]| {
                    engine.process_frame(l, r)
                });
                if engine.faulted() {
                    println!("# Preset fault {name}");
                }
            }
            Err(error) => println!("{name}\tPREPARE ERROR {error}"),
        }
    }
}
