use reverb_ir::IrAsset;
use reverb_ir::offline::*;

const LIMITS: Limits = Limits {
    max_frames: 100_000,
    max_work: 20_000_000,
};
fn asset(channels: Vec<Vec<f32>>) -> IrAsset {
    IrAsset::from_channels(48_000, channels, LIMITS.max_frames).unwrap()
}
fn analysis() -> DecayAnalysis {
    DecayAnalysis {
        upper_db: -5.0,
        lower_db: -25.0,
        min_points: 100,
        min_r_squared: 0.99,
    }
}

#[test]
fn edits_are_ordered_non_destructive_and_serializable() {
    let raw = asset(vec![vec![1.0, 2.0, 3.0, 4.0], vec![10.0, 20.0, 30.0, 40.0]]);
    let recipe = EditRecipe {
        version: ALGORITHM_VERSION,
        original_id: raw.content_id(),
        edits: vec![
            Edit::Trim { start: 1, end: 4 },
            Edit::Reverse,
            Edit::Envelope {
                fade_in: 0,
                fade_out: 1,
            },
        ],
    };
    let recipe: EditRecipe =
        serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
    let control = JobControl::default();
    let edited = render_edits(&raw, &recipe, &mut Job::new(LIMITS, &control)).unwrap();
    assert_eq!(
        edited.channels(),
        &[vec![4.0, 3.0, 0.0], vec![40.0, 30.0, 0.0]]
    );
    assert_eq!(raw.channels()[0], [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(
        waveform(&edited, 2, &mut Job::new(LIMITS, &control)).unwrap()[0],
        [[4.0, 4.0], [0.0, 3.0]]
    );
    assert!(control.completed() > 0);
}

#[test]
fn stretch_preserves_channel_timing_and_changes_duration() {
    let mut v = vec![0.0; 128];
    v[40] = 1.0;
    let a = asset(vec![v.clone(), v]);
    let recipe = EditRecipe {
        version: ALGORITHM_VERSION,
        original_id: a.content_id(),
        edits: vec![Edit::Stretch(Stretch {
            ratio: 2.0,
            sinc_radius: 12,
        })],
    };
    let b = render_edits(&a, &recipe, &mut Job::new(LIMITS, &JobControl::default())).unwrap();
    assert_eq!(b.frames(), 256);
    assert_eq!(b.channels()[0], b.channels()[1]);
    assert!((b.channels()[0][80] - 1.0).abs() < 1e-6);
}

#[test]
fn band_decay_measures_and_shortens_exponential_response() {
    let a = asset(vec![
        (0..96_000)
            .map(|i| 10.0_f64.powf(-3.0 * f64::from(i) / 48_000.0) as f32)
            .collect(),
    ]);
    let control = JobControl::default();
    let mut job = Job::new(LIMITS, &control);
    let before = analyze(&a, &[], analysis(), &mut job).unwrap()[0]
        .rt60_seconds
        .unwrap();
    assert!((before - 1.0).abs() < 0.01);
    let b = edit_decay(
        &a,
        &[],
        &[BandDecay {
            target_seconds: 0.5,
            max_gain: 1.0,
        }],
        analysis(),
        &mut job,
    )
    .unwrap();
    let after = analyze(&b, &[], analysis(), &mut job).unwrap()[0]
        .rt60_seconds
        .unwrap();
    assert!((after - 0.5).abs() < 0.01);
    assert!(
        analyze(&asset(vec![vec![0.0; 100]]), &[], analysis(), &mut job).unwrap()[0]
            .rt60_seconds
            .is_none()
    );
    let same = edit_band_gain(&a, &[200.0, 2000.0], &[1.0; 3], &mut job).unwrap();
    assert!(
        a.channels()[0]
            .iter()
            .zip(&same.channels()[0])
            .all(|(x, y)| (x - y).abs() < 1e-7)
    );
}

#[test]
fn morph_has_explicit_alignment_polarity_and_exact_endpoints() {
    let a = asset(vec![vec![1.0, 2.0]]);
    let b = asset(vec![vec![3.0, 4.0, 5.0]]);
    let align = Alignment {
        delay_a: 1,
        delay_b: 0,
        gain_a: 1.0,
        gain_b: -1.0,
    };
    let control = JobControl::default();
    let mut job = Job::new(LIMITS, &control);
    let left = morph(&a, &b, align, 0.0, &mut job).unwrap();
    let right = morph(&a, &b, align, 1.0, &mut job).unwrap();
    let middle = morph(&a, &b, align, 0.5, &mut job).unwrap();
    assert_eq!(left.channels()[0], [0.0, 1.0, 2.0]);
    assert_eq!(right.channels()[0], [-3.0, -4.0, -5.0]);
    assert_eq!(middle.channels()[0], [-1.5; 3]);
}

#[test]
fn generated_noise_is_seeded_and_room_has_physical_arrivals() {
    let config = Procedural {
        rate: 48_000,
        frames: 4096,
        seed: 42,
        band_edges_hz: vec![1000.0],
        bands: vec![
            NoiseBand {
                rt60_seconds: 1.0,
                gain: 0.1
            };
            2
        ],
        reflections: vec![vec![Reflection {
            delay_samples: 1.5,
            gain: 1.0,
        }]],
        late_start: 10,
        attack_frames: 20,
    };
    let control = JobControl::default();
    let mut job = Job::new(LIMITS, &control);
    let a = generate_procedural(&config, &mut job).unwrap();
    let b = generate_procedural(&config, &mut job).unwrap();
    assert_eq!(a.content_id(), b.content_id());
    assert_eq!(&a.channels()[0][..3], &[0.0, 0.5, 0.5]);
    let mut room = Room {
        rate: 48_000,
        frames: 2000,
        dimensions_m: [8.0, 8.0, 8.0],
        sources_m: vec![[1.0, 4.0, 4.0]],
        receivers: vec![Receiver {
            position_m: [2.0, 4.0, 4.0],
        }],
        speed_m_s: 480.0,
        band_edges_hz: vec![],
        walls: std::array::from_fn(|_| Wall {
            absorption: vec![1.0],
        }),
        max_order: 1,
        include_direct: true,
        reference_distance_m: 1.0,
    };
    let direct = generate_room(&room, &mut job).unwrap();
    assert_eq!(direct.channels()[0][100], 1.0);
    room.include_direct = false;
    room.walls[0].absorption[0] = 0.0;
    let reflection = generate_room(&room, &mut job).unwrap();
    assert_eq!(reflection.channels()[0][100], 0.0);
    assert!((reflection.channels()[0][300] - 1.0 / 3.0).abs() < 1e-6);
}

#[test]
fn cancellation_and_work_limits_reject_without_mutating_source() {
    let a = asset(vec![vec![1.0; 20]]);
    let recipe = EditRecipe {
        version: ALGORITHM_VERSION,
        original_id: a.content_id(),
        edits: vec![Edit::Reverse],
    };
    let control = JobControl::default();
    control.cancel();
    assert!(matches!(
        render_edits(&a, &recipe, &mut Job::new(LIMITS, &control)),
        Err(OfflineError::Cancelled)
    ));
    let control = JobControl::default();
    let tiny = Limits {
        max_frames: 20,
        max_work: 1,
    };
    assert!(matches!(
        render_edits(&a, &recipe, &mut Job::new(tiny, &control)),
        Err(OfflineError::ResourceLimit)
    ));
    assert_eq!(a.channels()[0], [1.0; 20]);
}

#[test]
fn peak_normalization_is_linked_non_destructive_and_silent_safe() {
    let raw = asset(vec![vec![0.25, -0.5], vec![0.125, 0.25]]);
    let normalize = |raw: &IrAsset| {
        let recipe = EditRecipe {
            version: ALGORITHM_VERSION,
            original_id: raw.content_id(),
            edits: vec![Edit::NormalizePeak],
        };
        render_edits(raw, &recipe, &mut Job::new(LIMITS, &JobControl::default())).unwrap()
    };
    let edited = normalize(&raw);
    assert_eq!(edited.channels(), &[vec![0.5, -1.0], vec![0.25, 0.5]]);
    assert_eq!(raw.channels()[0], [0.25, -0.5]);
    let silent = asset(vec![vec![0.0; 2]]);
    assert_eq!(normalize(&silent), silent);
}
