use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_hybrid::render::{RenderRecipe, render_algorithmic};
use reverb_ir::offline::{ALGORITHM_VERSION, Job, JobControl, Limits};
use reverb_presets::Settings;

#[test]
fn algorithmic_capture_is_independent_and_repeatable() {
    let recipe = RenderRecipe {
        version: ALGORITHM_VERSION,
        settings: Settings::default(),
        spec: PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap(),
        frames: 8192,
        stimulus: 1.0,
    };
    let control = JobControl::default();
    let mut job = Job::new(
        Limits {
            max_frames: recipe.frames,
            max_work: 1_000_000,
        },
        &control,
    );
    let a = render_algorithmic(&recipe, &mut job).unwrap();
    let b = render_algorithmic(&recipe, &mut job).unwrap();
    assert_eq!(a.asset.channels().len(), 4);
    assert_eq!(a.asset.content_id(), b.asset.content_id());
    assert!(a.asset.channels().iter().flatten().any(|v| v.abs() > 1e-8));
    assert_eq!(a.recipe.settings, recipe.settings);
}
