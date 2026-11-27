use std::{hint::black_box, time::Instant};

use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::PassThrough;

fn main() {
    let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo)
        .expect("valid benchmark setup");
    let mut engine = PassThrough::new(spec);
    let start = Instant::now();
    let frames = 48_000 * 10;
    for _ in 0..frames {
        black_box(engine.process_frame(black_box(0.25), black_box(-0.25)));
    }
    let elapsed = start.elapsed();
    println!(
        "Dry smoke benchmark: {frames} frames in {elapsed:?}; not a reverb performance measurement"
    );
}
