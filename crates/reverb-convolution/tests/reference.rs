use reverb_convolution::{Convolver, Frame, Matrix, PrepareError, PrepareLimits, direct_reference};

const LIMITS: PrepareLimits = PrepareLimits {
    max_ir_frames: 100_000,
    max_buffer_bytes: 32 * 1024 * 1024,
};

fn signal(n: usize, seed: u32) -> Vec<f32> {
    let mut state = seed;
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) as f32 / 16_777_216.0 - 0.5) * 0.1
        })
        .collect()
}

fn compare(matrix: Matrix<'_>, input: &[Frame], partitions: &[usize]) {
    let expected = direct_reference(matrix, input);
    let mut dsp = Convolver::prepare_nonuniform(matrix, partitions, LIMITS).unwrap();
    assert_eq!(dsp.latency_samples(), 0);
    let mut actual = input.to_vec();
    actual.resize(expected.len(), [0.0; 2]);
    let chunks = [1, 32, 64, 7, 128, 256, 512, 1024, 3];
    let mut offset = 0;
    for n in chunks.into_iter().cycle() {
        if offset == actual.len() {
            break;
        }
        let end = (offset + n).min(actual.len());
        dsp.process(&mut actual[offset..end]);
        offset = end;
    }
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        for (x, y) in a.iter().zip(b) {
            assert!(
                (*x - y).abs() < 2.0e-4,
                "index {i}, actual {x}, expected {y}"
            );
        }
    }
    // Drain padded FFT state, then verify that sleeping and resuming is safe.
    for _ in 0..matrix.len() + 4096 {
        dsp.process_frame([0.0; 2]);
    }
    assert!(!dsp.has_pending());
    assert_eq!(dsp.process_frame([0.0; 2]), [0.0; 2]);
    let mut impulse = vec![[0.0; 2]; matrix.len()];
    impulse[0] = [1.0, -0.5];
    let reference = direct_reference(matrix, &impulse[..1]);
    dsp.process(&mut impulse);
    for (a, b) in impulse.iter().zip(reference) {
        for (x, y) in a.iter().zip(b) {
            assert!((*x - y).abs() < 2.0e-4);
        }
    }
}

#[test]
fn all_transfer_matrices_and_block_boundaries() {
    let ll = signal(1501, 1);
    let lr = signal(701, 2);
    let rl = signal(39, 3);
    let rr = signal(2003, 4);
    let left = signal(1101, 5);
    let right = signal(1101, 6);
    let input = left
        .into_iter()
        .zip(right)
        .map(|(l, r)| [l, r])
        .collect::<Vec<_>>();
    for matrix in [
        Matrix::mono_to_stereo(&ll, &rl),
        Matrix::stereo(&ll, &rr),
        Matrix::true_stereo(&ll, &lr, &rl, &rr),
    ] {
        for sizes in [&[32][..], &[16, 64, 256][..], &[8, 32, 128, 512][..]] {
            compare(matrix, &input, sizes);
        }
    }
}

#[test]
fn impulses_at_partition_boundaries_and_cross_paths() {
    let mut ll = vec![0.0; 130];
    let mut lr = ll.clone();
    let mut rl = ll.clone();
    let mut rr = ll.clone();
    ll[0] = 0.5;
    lr[16] = 0.25;
    rl[64] = -0.75;
    rr[129] = 1.0;
    let matrix = Matrix::true_stereo(&ll, &lr, &rl, &rr);
    compare(matrix, &[[1.0, 0.0]], &[16, 64]);
    compare(matrix, &[[0.0, 1.0]], &[16, 64]);
}

#[test]
fn rejects_invalid_or_over_budget_preparation() {
    let m = Matrix::stereo(&[1.0], &[1.0]);
    assert!(matches!(
        Convolver::prepare_nonuniform(m, &[32, 16], LIMITS),
        Err(PrepareError::InvalidPartition)
    ));
    assert!(matches!(
        Convolver::prepare(m, 3, LIMITS),
        Err(PrepareError::InvalidPartition)
    ));
    assert!(matches!(
        Convolver::prepare(
            m,
            32,
            PrepareLimits {
                max_ir_frames: 1,
                max_buffer_bytes: 0
            }
        ),
        Err(PrepareError::ResourceLimit)
    ));
    assert!(matches!(
        Convolver::prepare(Matrix::stereo(&[f32::NAN], &[1.0]), 32, LIMITS),
        Err(PrepareError::InvalidImpulse)
    ));
}
