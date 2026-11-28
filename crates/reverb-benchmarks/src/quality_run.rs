use reverb_benchmarks::quality::measure;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_effects::{HIGH_COST, LIGHTWEIGHT, StereoEffect, TEXTURE_IDS, trial_effect};
use reverb_engine::{Reverb, preview::preview_config};
use reverb_parameters::{DelayLines, DiffusionEngine};
use reverb_presets::{AUDITION_NAMES, audition};
use std::time::Instant;

mod load;
use load::FullLoad;

const RATE: u32 = 48_000;
const BLOCK: usize = 128;
const AMPLITUDE: f32 = 0.25;

fn report(
    name: &str,
    frames: usize,
    burst: bool,
    run: usize,
    mut process: impl FnMut([f32; 2]) -> [f32; 2],
) {
    let mut response = vec![[0.0; 2]; frames];
    let mut profile = FullLoad::new(frames.div_ceil(BLOCK), RATE);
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
        let start = Instant::now();
        for (frame, &x) in chunk.iter_mut().zip(source) {
            *frame = process([x, x]);
        }
        profile.end(start, chunk.len());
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
    // Energy-matched diagnostic, not LUFS or a latency-aligned comparison.
    let matched = (m.energy > 0.0).then(|| {
        let gain = (input_energy / m.energy).sqrt();
        let difference = response
            .iter()
            .zip(&input)
            .map(|(frame, &x)| {
                frame
                    .iter()
                    .map(|&y| (f64::from(y) * gain - f64::from(x)).powi(2))
                    .sum::<f64>()
            })
            .sum::<f64>();
        (
            20.0 * gain.log10(),
            difference / input_energy,
            m.peak * gain,
        )
    });
    let (gain_db, matched_difference, matched_peak) = (
        matched.map(|m| m.0),
        matched.map(|m| m.1),
        matched.map(|m| m.2),
    );
    let stimulus = if burst { "tone_burst" } else { "impulse" };
    println!(
        "{name}\t{stimulus}\t{}\t{:.6}\t{:.6}\t{:.6}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:.3}\t{:.3}\t{:.3}\t{}\t{run}\t{gain_db:?}\t{matched_difference:?}\t{matched_peak:?}",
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

#[derive(Default)]
struct Options {
    seconds: usize,
    repeat: usize,
    filter: String,
    preset_burst: bool,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut result = Self {
            repeat: 1,
            ..Self::default()
        };
        for arg in args {
            if arg == "--quality" {
                continue;
            }
            if arg == "--quality-preset-burst" {
                result.preset_burst = true;
            } else if let Some(value) = arg.strip_prefix("--quality-repeat=") {
                result.repeat = value.parse().map_err(|_| "Invalid repeat count")?;
                if !(1..=10).contains(&result.repeat) {
                    return Err("Repeat count must be 1..=10".into());
                }
            } else if let Some(value) = arg.strip_prefix("--quality-seconds=") {
                result.seconds = value.parse().map_err(|_| "Invalid response length")?;
                if !(6..=120).contains(&result.seconds) {
                    return Err("Response length must be 6..=120 seconds".into());
                }
            } else if let Some(value) = arg.strip_prefix("--quality-filter=") {
                result.filter = value.to_lowercase();
            } else {
                return Err(format!("Unknown quality option: {arg}"));
            }
        }
        Ok(result)
    }

    fn frames(&self, minimum: usize) -> usize {
        RATE as usize * minimum.max(self.seconds)
    }

    fn matches(&self, name: &str) -> bool {
        self.filter.is_empty() || name.to_lowercase().contains(&self.filter)
    }
}

pub(super) fn run() {
    let options = Options::parse(std::env::args().skip(1)).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    let spec = PrepareSpec::new(RATE as f32, BLOCK, BusLayout::StereoToStereo).unwrap();
    println!(
        "# Offline trial only; rate={RATE}, block={BLOCK}, input=[{AMPLITUDE},{AMPLITUDE}] at t=0, reset state, seed=42 for preset networks, 100% wet. FX additionally use a 0.5s 220/730/3100Hz tone burst with peak bound 0.25, reset between runs. Difference ratio is unaligned, not perceptual audibility. Time-varying and nonlinear responses are not LTI IRs."
    );
    println!(
        "# Decay bands: <250, 250-2000, 2000-8000, >8000 Hz; -5/-25 dB fits, R2>=0.9; finite truncation biases estimates. CPU measurements cover the full render. Spectral peaks are not modal estimates."
    );
    println!(
        "# run count={}, minimum response seconds={}, preset burst={}, filter={:?}; CPU statistics cover all blocks; matching gain and difference are finite-response energy diagnostics only.",
        options.repeat, options.seconds, options.preset_burst, options.filter
    );
    println!(
        "name\tstimulus\tframes\tpeak\tenergy_ratio\tdifference_ratio_unaligned\tcorrelation\tmono_ratio\techo_density\thalf_energy_s\tlast_100ms_ratio\tband_decay\tflatness\tpeaks_hz\tcpu_mean_pct\tcpu_peak_pct\tcpu_p99_pct\toverloads\trun\tenergy_match_gain_db\tenergy_matched_difference_ratio_unaligned\tenergy_matched_peak"
    );
    for run in 1..=options.repeat {
        run_once(spec, &options, run);
    }
}

fn run_once(spec: PrepareSpec, options: &Options, run: usize) {
    for lines in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
        for diffusion in [
            DiffusionEngine::Matrix,
            DiffusionEngine::AllPass,
            DiffusionEngine::Scattering,
        ] {
            let name = format!("FDN/{lines:?}/{diffusion:?}");
            if !options.matches(&name) {
                continue;
            }
            let config = preview_config(spec, lines, diffusion).expect("preview configuration");
            let mut engine = Reverb::prepare(spec, &config, 100.0).expect("preview engine");
            report(&name, options.frames(12), false, run, |[l, r]| {
                engine.process_frame(l, r)
            });
            if engine.faulted() {
                println!("# FDN fault {lines:?}/{diffusion:?}");
            }
        }
    }
    for &id in LIGHTWEIGHT.iter().chain(HIGH_COST).chain(TEXTURE_IDS) {
        if !options.matches(id) {
            continue;
        }
        let effect = trial_effect(id).expect("catalog entry");
        match StereoEffect::prepare(&effect, spec) {
            Ok(mut processor) => {
                report(id, options.frames(6), false, run, |x| processor.process(x));
                processor.reset();
                report(id, options.frames(6), true, run, |x| processor.process(x));
            }
            Err(error) => println!("{id}\tPREPARE ERROR {error:?}"),
        }
    }
    for (index, name) in AUDITION_NAMES.iter().enumerate() {
        if !options.matches(name) {
            continue;
        }
        let settings = audition(index).expect("audition candidate");
        match settings
            .prepare(spec)
            .and_then(|wet| Reverb::from_prepared(spec, wet, 100.0).map_err(|e| format!("{e:?}")))
        {
            Ok(mut engine) => {
                report(name, options.frames(12), false, run, |[l, r]| {
                    engine.process_frame(l, r)
                });
                if engine.faulted() {
                    println!("# Preset fault {name}");
                }
                if options.preset_burst {
                    engine.reset();
                    report(name, options.frames(12), true, run, |[l, r]| {
                        engine.process_frame(l, r)
                    });
                    if engine.faulted() {
                        println!("# Preset burst fault {name}");
                    }
                }
            }
            Err(error) => println!("{name}\tPREPARE ERROR {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_options_preserve_defaults_and_bound_long_runs() {
        let parse = |args: &[&str]| Options::parse(args.iter().map(|s| (*s).to_owned()));
        let defaults = parse(&["--quality"]).unwrap();
        assert_eq!(defaults.repeat, 1);
        assert_eq!(defaults.frames(6), RATE as usize * 6);
        assert!(!defaults.preset_burst);
        let long = parse(&[
            "--quality-repeat=3",
            "--quality-seconds=30",
            "--quality-filter=MiSt",
            "--quality-preset-burst",
        ])
        .unwrap();
        assert_eq!(long.frames(12), RATE as usize * 30);
        assert_eq!(long.repeat, 3);
        assert!(long.matches("Lingering Mist"));
        assert!(!long.matches("Soft Cloud"));
        assert!(long.preset_burst);
        assert!(parse(&["--quality-seconds=121"]).is_err());
        assert!(parse(&["--quality-repeat=0"]).is_err());
    }
}
