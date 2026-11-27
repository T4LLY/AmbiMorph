use reverb_ir::IrAsset;
use reverb_ir::offline::{
    ALGORITHM_VERSION, Edit, EditRecipe, Job, JobControl, Limits, OfflineError,
    PitchPreservingStretch, render_edits,
};

fn source() -> IrAsset {
    let signal: Vec<_> = (0..24_000)
        .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
        .collect();
    IrAsset::from_channels(48_000, vec![signal.clone(), signal], 100_000).unwrap()
}

fn recipe(asset: &IrAsset, ratio: f64) -> EditRecipe {
    EditRecipe {
        version: ALGORITHM_VERSION,
        original_id: asset.content_id(),
        edits: vec![Edit::PitchPreservingStretch(PitchPreservingStretch {
            ratio,
            window_ms: 40.0,
        })],
    }
}

const LIMITS: Limits = Limits {
    max_frames: 100_000,
    max_work: 30_000_000,
};

#[test]
fn duration_changes_without_varispeed_and_channels_stay_aligned() {
    let raw = source();
    for ratio in [0.5, 1.0, 2.0] {
        let recipe = recipe(&raw, ratio);
        let recipe: EditRecipe =
            serde_json::from_str(&serde_json::to_string(&recipe).unwrap()).unwrap();
        let control = JobControl::default();
        let edited = render_edits(&raw, &recipe, &mut Job::new(LIMITS, &control)).unwrap();
        assert_eq!(edited.frames(), (24_000.0 * ratio) as usize);
        assert_eq!(edited.channels()[0], edited.channels()[1]);
        if ratio == 1.0 {
            assert_eq!(edited.channels(), raw.channels());
        }
        let signal = &edited.channels()[0];
        let middle = &signal[signal.len() / 4..signal.len() * 3 / 4];
        let crossings = middle
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        let hz = crossings as f64 * 48_000.0 / middle.len() as f64;
        assert!((hz - 440.0).abs() < 20.0, "{ratio}: {hz} Hz");
    }
}

#[test]
fn stretch_obeys_limits_and_cancellation() {
    let raw = source();
    let control = JobControl::default();
    let small = Limits {
        max_frames: 30_000,
        ..LIMITS
    };
    assert!(matches!(
        render_edits(&raw, &recipe(&raw, 2.0), &mut Job::new(small, &control)),
        Err(OfflineError::ResourceLimit)
    ));
    let low_work = Limits {
        max_work: 100_000,
        ..LIMITS
    };
    assert!(matches!(
        render_edits(&raw, &recipe(&raw, 2.0), &mut Job::new(low_work, &control)),
        Err(OfflineError::ResourceLimit)
    ));
    control.cancel();
    assert!(matches!(
        render_edits(&raw, &recipe(&raw, 2.0), &mut Job::new(LIMITS, &control)),
        Err(OfflineError::Cancelled)
    ));
    assert!(matches!(
        render_edits(
            &raw,
            &recipe(&raw, f64::NAN),
            &mut Job::new(LIMITS, &JobControl::default())
        ),
        Err(OfflineError::InvalidParameter)
    ));
}
