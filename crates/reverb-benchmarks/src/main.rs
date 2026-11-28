mod load;
mod qualification;
mod quality_run;

use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::{Reverb, preview::preview_config, profiling::BlockProfiler};
use reverb_parameters::{DelayLines, DiffusionEngine};
use std::hint::black_box;

fn main() {
    if std::env::args().any(|arg| arg == "--matrix" || arg == "--endurance") {
        if !qualification::run() {
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|arg| arg == "--quality") {
        quality_run::run();
        return;
    }
    let rate = 48_000.0;
    let block = 128;
    let spec =
        PrepareSpec::new(rate, block, BusLayout::StereoToStereo).expect("valid benchmark setup");
    for lines in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
        for diffusion in [
            DiffusionEngine::Matrix,
            DiffusionEngine::AllPass,
            DiffusionEngine::Scattering,
        ] {
            for scalar in [true, false] {
                let config =
                    preview_config(spec, lines, diffusion).expect("valid preview configuration");
                let mut engine =
                    Reverb::prepare(spec, &config, 100.0).expect("valid preview engine");
                engine.network_mut().force_scalar(scalar);
                let mut profile = BlockProfiler::<3750>::default();
                profile.enable(true);
                for b in 0..3750 {
                    let start = profile.begin();
                    for i in 0..block {
                        let input = if (b * block + i) % 48_000 == 0 {
                            0.25
                        } else {
                            0.0
                        };
                        black_box(engine.process_frame(black_box(input), 0.0));
                    }
                    profile.end(start, block, rate);
                }
                let m = profile.summary();
                println!(
                    "{lines:?} {diffusion:?} {:?}: mean {:.2}%, peak {:.2}%, p99 {:.2}%, overloads {}",
                    engine.network().mix_kernel(),
                    m.mean * 100.0,
                    m.peak * 100.0,
                    m.p99 * 100.0,
                    m.overloads
                );
            }
        }
    }
    println!("Offline fixed-config measurements; not DAW or qualification measurements.");
}
