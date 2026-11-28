//! Offline qualification fixtures, not acceptance thresholds or DAW measurements.
use crate::load::FullLoad;
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::{Reverb, preview::preview_config};
use reverb_parameters::{DelayLines, DiffusionEngine};
use reverb_presets::{AUDITION_NAMES, audition};
use std::time::Instant;

mod endurance;

const RATES: [u32; 4] = [44_100, 48_000, 96_000, 192_000];
const BLOCKS: [usize; 6] = [32, 64, 128, 256, 512, 1024];
const LAYOUTS: [BusLayout; 2] = [BusLayout::MonoToStereo, BusLayout::StereoToStereo];
const LINES: [DelayLines; 3] = [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen];
const DIFFUSIONS: [DiffusionEngine; 3] = [
    DiffusionEngine::Matrix,
    DiffusionEngine::AllPass,
    DiffusionEngine::Scattering,
];

pub(crate) fn run() -> bool {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let matrix = args.iter().any(|arg| arg == "--matrix");
    let endurance = args.iter().any(|arg| arg == "--endurance");
    let mut seconds = if matrix { 1 } else { 60 };
    for arg in &args {
        if let Some(value) = arg.strip_prefix("--seconds=") {
            match value.parse::<u32>() {
                Ok(n @ 1..=3600) => seconds = n,
                _ => {
                    eprintln!("--seconds must be in 1..=3600");
                    return false;
                }
            }
        } else if arg != "--matrix" && arg != "--endurance" {
            eprintln!("Unknown qualification option: {arg}");
            return false;
        }
    }
    if matrix == endurance {
        eprintln!("Select exactly one of --matrix or --endurance");
        return false;
    }
    // Bound storage and the scope of the full matrix; use endurance for long runs.
    if matrix && seconds > 30 {
        eprintln!("Matrix duration must be at most 30 seconds per case");
        return false;
    }
    println!(
        "# AmbiMorph {} offline qualification; no product pass thresholds; seconds={seconds}",
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "case\trate\tblock\tbus\tkernel_requested\tkernel_selected\tframes\tmean_pct\tpeak_pct\tp99_pct\toverloads\tpeak\tenergy\tfx_memory_bytes\tstatus"
    );
    let failures = if matrix {
        run_matrix(seconds)
    } else {
        run_endurance(seconds)
    };
    eprintln!(
        "Structural/finite/reset failures: {failures}; overloads and acoustic values require review"
    );
    failures == 0
}

fn run_matrix(seconds: u32) -> usize {
    let mut failures = 0;
    for rate in RATES {
        for block in BLOCKS {
            for layout in LAYOUTS {
                let spec = PrepareSpec::new(rate as f32, block, layout).expect("matrix spec");
                for lines in LINES {
                    for diffusion in DIFFUSIONS {
                        for scalar in [true, false] {
                            let name = format!("FDN/{lines:?}/{diffusion:?}");
                            let engine = preview_config(spec, lines, diffusion)
                                .and_then(|config| Reverb::prepare(spec, &config, 100.0))
                                .map_err(|error| format!("{error:?}"));
                            failures += (!report(&name, spec, scalar, seconds, engine)) as usize;
                        }
                    }
                }
            }
        }
    }
    failures
}

fn run_endurance(seconds: u32) -> usize {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).expect("endurance spec");
    let mut failures = 0;
    for (index, name) in AUDITION_NAMES.iter().enumerate() {
        let settings = audition(index).expect("audition candidate");
        let engine = settings.prepare(spec).and_then(|wet| {
            Reverb::from_prepared(spec, wet, 100.0).map_err(|error| format!("{error:?}"))
        });
        failures += (!report(name, spec, false, seconds, engine)) as usize;
    }
    failures + endurance::run(spec, seconds)
}

fn stimulus(index: usize, rate: usize) -> [f32; 2] {
    // Deterministic short bursts, followed by quiet intervals; asymmetric stereo.
    let position = index % rate;
    if position == 0 {
        [0.25, -0.125]
    } else if position < rate / 8 {
        let x = if position % 97 < 48 { 0.08 } else { -0.08 };
        [x, -x * 0.5]
    } else {
        [0.0; 2]
    }
}

fn report(
    name: &str,
    spec: PrepareSpec,
    scalar: bool,
    seconds: u32,
    engine: Result<Reverb, String>,
) -> bool {
    let rate = spec.sample_rate() as u32;
    let block = spec.max_block_size();
    let layout = spec.layout();
    let requested = if scalar { "scalar" } else { "auto" };
    let mut engine = match engine {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("{name} {rate} {block} {layout:?} {requested}: prepare failed: {error}");
            return false;
        }
    };
    engine.network_mut().force_scalar(scalar);
    let kernel = engine.network().mix_kernel();
    let frames = rate as usize * seconds as usize;
    // Warm up one tenth of a second, then start from cleared state.
    for i in 0..rate as usize / 10 {
        let [l, r] = stimulus(i, rate as usize);
        std::hint::black_box(engine.process_frame(l, r));
    }
    engine.reset();
    let mut load = FullLoad::new(frames.div_ceil(block), rate);
    let mut input = vec![[0.0; 2]; block];
    let mut output = vec![[0.0; 2]; block];
    let mut peak = 0.0_f64;
    let mut energy = 0.0_f64;
    let mut valid = true;
    for offset in (0..frames).step_by(block) {
        let count = block.min(frames - offset);
        for (i, x) in input[..count].iter_mut().enumerate() {
            *x = stimulus(offset + i, rate as usize);
        }
        let start = Instant::now();
        for (&[l, r], y) in input[..count].iter().zip(&mut output[..count]) {
            *y = engine.process_frame(l, r);
        }
        load.end(start, count);
        valid &= !engine.faulted();
        for &y in output[..count].iter().flatten() {
            valid &= y.is_finite();
            let y = f64::from(y);
            peak = peak.max(y.abs());
            energy += y * y;
        }
    }
    let memory = engine.fx_memory_bytes();
    // Test reset across a short silence, not just the first output frame.
    engine.reset();
    for _ in 0..rate / 4 {
        valid &= engine.process_frame(0.0, 0.0) == [0.0; 2];
    }
    valid &= !engine.faulted() && energy.is_finite() && energy > 0.0;
    let m = load.summary();
    let status = if valid { "OK" } else { "FAIL" };
    println!(
        "{name}\t{rate}\t{block}\t{layout:?}\t{requested}\t{kernel:?}\t{frames}\t{:.6}\t{:.6}\t{:.6}\t{}\t{peak:.9}\t{energy:.9}\t{memory}\t{status}",
        m.mean * 100.0,
        m.peak * 100.0,
        m.p99 * 100.0,
        m.overloads
    );
    valid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualification_matrix_cardinality() {
        assert_eq!(
            RATES.len() * BLOCKS.len() * LAYOUTS.len() * LINES.len() * DIFFUSIONS.len() * 2,
            864
        );
    }

    #[test]
    fn scalar_and_auto_agree_on_asymmetric_stimulus() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        for lines in LINES {
            for diffusion in DIFFUSIONS {
                let config = preview_config(spec, lines, diffusion).unwrap();
                let mut scalar = Reverb::prepare(spec, &config, 100.0).unwrap();
                let mut auto = Reverb::prepare(spec, &config, 100.0).unwrap();
                scalar.network_mut().force_scalar(true);
                for i in 0..8192 {
                    let [l, r] = stimulus(i, 48_000);
                    let a = scalar.process_frame(l, r);
                    let b = auto.process_frame(l, r);
                    assert!(a.iter().all(|x| x.is_finite()));
                    assert_eq!(a, b, "{lines:?}/{diffusion:?} frame {i}");
                }
                assert!(!scalar.faulted() && !auto.faulted());
            }
        }
    }
}
