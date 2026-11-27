use reverb_ir::{IrAsset, IrError, Mapping, ResampleGain, WavLimits, parse_wav};

const LIMITS: WavLimits = WavLimits {
    max_file_bytes: 4096,
    max_frames: 1024,
};
fn wav(format: u16, channels: u16, bits: u16, samples: &[u8]) -> Vec<u8> {
    let frame_bytes = channels * (bits / 8);
    let rate = 48_000_u32;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&(36 + samples.len() as u32 + samples.len() as u32 % 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&format.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(frame_bytes)).to_le_bytes());
    bytes.extend_from_slice(&frame_bytes.to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    bytes.extend_from_slice(samples);
    if !samples.len().is_multiple_of(2) {
        bytes.push(0);
    }
    bytes
}

#[test]
fn wav_decoding_and_mapping() {
    let data = wav(1, 4, 16, &[0, 64, 0, 192, 0, 32, 0, 96]);
    let asset = parse_wav(&data, LIMITS).unwrap();
    assert_eq!(
        asset.channels(),
        &[vec![0.5], vec![-0.5], vec![0.25], vec![0.75]]
    );
    let paths = Mapping::TrueStereo {
        ll: 0,
        lr: 2,
        rl: 1,
        rr: 3,
    }
    .paths(&asset)
    .unwrap();
    assert_eq!(paths, [&[0.5][..], &[0.25][..], &[-0.5][..], &[0.75][..]]);
    assert_eq!(
        asset.content_id(),
        parse_wav(&data, LIMITS).unwrap().content_id()
    );
    let two = IrAsset::from_channels(48_000, vec![vec![0.5], vec![0.25]], 1).unwrap();
    assert_eq!(
        Mapping::TrueStereo {
            ll: 0,
            lr: 1,
            rl: 0,
            rr: 1
        }
        .paths(&two),
        Err(IrError::InvalidMapping)
    );
    let pcm24 = parse_wav(&wav(1, 1, 24, &[0, 0, 128]), LIMITS).unwrap();
    assert_eq!(pcm24.channels()[0], [-1.0]);
}

#[test]
fn rejects_bad_files_and_nonfinite_data() {
    assert!(matches!(
        parse_wav(&wav(3, 1, 32, &f32::NAN.to_le_bytes()), LIMITS),
        Err(IrError::NonFinite)
    ));
    let mut bytes = wav(1, 1, 16, &[0, 1]);
    assert!(matches!(
        parse_wav(
            &bytes,
            WavLimits {
                max_file_bytes: 12,
                max_frames: 10
            }
        ),
        Err(IrError::ResourceLimit)
    ));
    bytes.pop();
    assert!(matches!(
        parse_wav(&bytes, LIMITS),
        Err(IrError::InvalidFormat)
    ));
}

#[test]
fn resampling_preserves_time_and_original_asset() {
    let mut signal = vec![0.0; 480];
    signal[120] = 1.0;
    let asset = IrAsset::from_channels(48_000, vec![signal], 480).unwrap();
    for rate in [44_100, 48_000, 96_000, 192_000] {
        let result = asset
            .resample(rate, 16, 1920, ResampleGain::ImpulseArea)
            .unwrap();
        assert_eq!(result.frames(), (480 * rate as usize).div_ceil(48_000));
        let peak = result.channels()[0]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        assert!((peak as f64 / f64::from(rate) - 120.0 / 48_000.0).abs() <= 1.0 / f64::from(rate));
        let area: f32 = result.channels()[0].iter().sum();
        assert!((area - 1.0).abs() < 0.01, "{rate}: {area}");
    }
    assert_eq!(asset.frames(), 480);
    assert_eq!(asset.channels()[0][120], 1.0);
}
