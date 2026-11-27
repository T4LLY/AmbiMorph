use std::{hint::black_box, time::Instant};

use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::Reverb;
use reverb_engine::preview::preview_config;
use reverb_parameters::{DelayLines, DiffusionEngine};

fn main() {
    let rate = 48_000.0;
    let spec =
        PrepareSpec::new(rate, 128, BusLayout::StereoToStereo).expect("valid benchmark setup");
    let frames = 48_000 * 10;
    for lines in [DelayLines::Four, DelayLines::Eight, DelayLines::Sixteen] {
        for diffusion in [
            DiffusionEngine::Matrix,
            DiffusionEngine::AllPass,
            DiffusionEngine::Scattering,
        ] {
            let config =
                preview_config(spec, lines, diffusion).expect("valid preview configuration");
            let mut engine = Reverb::prepare(spec, &config, 100.0).expect("valid preview engine");
            let start = Instant::now();
            for i in 0..frames {
                let input = if i % 48_000 == 0 { 0.25 } else { 0.0 };
                black_box(engine.process_frame(black_box(input), 0.0));
            }
            let elapsed = start.elapsed();
            let load = elapsed.as_secs_f64() / (f64::from(frames) / f64::from(rate));
            println!(
                "{lines:?} {diffusion:?}: {elapsed:?}, offline mean load {:.2}%",
                load * 100.0
            );
        }
    }
    println!("Offline fixed-config preview; not a DAW/P99 or qualification measurement.");
}
