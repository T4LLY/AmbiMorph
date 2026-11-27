//! Offline CPU/peak/P99 and memory comparison, not a qualification result.
use reverb_convolution::{Convolver, Matrix, PrepareLimits};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    for rate in [44_100_usize, 48_000, 96_000, 192_000] {
        let taps = (0..rate * 2)
            .map(|i| (i as f32 * 0.1).sin() * (-5.0 * i as f32 / rate as f32).exp() * 0.001)
            .collect::<Vec<_>>();
        for sizes in [&[64][..], &[64, 256, 1024, 4096][..]] {
            let mut dsp = Convolver::prepare_nonuniform(
                Matrix::true_stereo(&taps, &taps, &taps, &taps),
                sizes,
                PrepareLimits {
                    max_ir_frames: taps.len(),
                    max_buffer_bytes: 512 * 1024 * 1024,
                },
            )
            .unwrap();
            let mut loads = Vec::with_capacity(256);
            for b in 0..256 {
                let block = 128;
                let start = Instant::now();
                for i in 0..block {
                    let sample = ((b * block + i) as f32 * 0.01).sin() * 0.25;
                    black_box(dsp.process_frame(black_box([sample, -sample])));
                }
                loads.push(start.elapsed().as_secs_f64() * rate as f64 / block as f64);
            }
            loads.sort_by(f64::total_cmp);
            let mean = loads.iter().sum::<f64>() / loads.len() as f64;
            let p99 = loads[(99 * loads.len()).div_ceil(100) - 1];
            println!(
                "{rate} Hz {sizes:?}: mean {:.2}%, peak {:.2}%, p99 {:.2}%, buffers <= {} bytes, PDC {}",
                mean * 100.0,
                loads[loads.len() - 1] * 100.0,
                p99 * 100.0,
                dsp.buffer_bytes_upper_bound(),
                dsp.latency_samples()
            );
        }
    }
}
