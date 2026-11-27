//! Offline rendering of a fresh algorithmic graph; never uses the live DSP.
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_engine::Reverb;
use reverb_engine::transition::PreparedWet;
use reverb_ir::IrAsset;
use reverb_ir::offline::{ALGORITHM_VERSION, Job, OfflineError};

/// Control-side contract; rendering must exclude an installed hybrid router.
pub trait AlgorithmicSettings: Clone {
    fn prepare_algorithmic(&self, spec: PrepareSpec) -> Result<Box<PreparedWet>, String>;
}

#[derive(Clone, Debug)]
pub struct RenderRecipe<S> {
    pub version: u32,
    /// Includes delay and spatial seeds and complete FX assignments.
    pub settings: S,
    pub spec: PrepareSpec,
    pub frames: usize,
    pub stimulus: f32,
}

#[derive(Debug)]
pub enum RenderError {
    Offline(OfflineError),
    Graph(String),
    Fault,
}
impl From<OfflineError> for RenderError {
    fn from(value: OfflineError) -> Self {
        Self::Offline(value)
    }
}

#[derive(Debug)]
pub struct RenderedIr<S> {
    pub asset: IrAsset,
    pub recipe: RenderRecipe<S>,
}

/// Capture the wet-only response (unity host output gain, fresh state, no
/// freeze). Stereo uses independent left and right excitations and records
/// LL, LR, RL, RR; mono uses one excitation and records L, R. This is a
/// snapshot at the specified stimulus, not a proof of linear/time invariance.
pub fn render_algorithmic<S: AlgorithmicSettings>(
    recipe: &RenderRecipe<S>,
    job: &mut Job<'_>,
) -> Result<RenderedIr<S>, RenderError> {
    let rate = recipe.spec.sample_rate();
    if recipe.version != ALGORITHM_VERSION
        || rate.fract() != 0.0
        || !recipe.stimulus.is_finite()
        || recipe.stimulus == 0.0
    {
        return Err(OfflineError::InvalidParameter.into());
    }
    let inputs = if recipe.spec.layout() == BusLayout::MonoToStereo {
        1
    } else {
        2
    };
    job.frames(recipe.frames, 2 * inputs)?;
    let mut channels = vec![vec![0.0; recipe.frames]; 2 * inputs];
    let (left, right) = channels.split_at_mut(inputs);
    for (input, (left, right)) in left.iter_mut().zip(right).enumerate() {
        job.step(1)?;
        let wet = recipe
            .settings
            .prepare_algorithmic(recipe.spec)
            .map_err(RenderError::Graph)?;
        let mut reverb = Reverb::from_prepared(recipe.spec, wet, 100.0)
            .map_err(|error| RenderError::Graph(format!("{error:?}")))?;
        for (i, (left, right)) in left.iter_mut().zip(right).enumerate() {
            job.step(1)?;
            let impulse = if i == 0 { recipe.stimulus } else { 0.0 };
            let frame = if input == 0 {
                [impulse, 0.0]
            } else {
                [0.0, impulse]
            };
            let [l, r] = reverb.process_frame(frame[0], frame[1]);
            if reverb.faulted() {
                return Err(RenderError::Fault);
            }
            *left = l;
            *right = r;
        }
    }
    job.step(1)?;
    let asset = IrAsset::from_channels(rate as u32, channels, job.max_frames())
        .map_err(OfflineError::from)?;
    Ok(RenderedIr {
        asset,
        recipe: recipe.clone(),
    })
}
