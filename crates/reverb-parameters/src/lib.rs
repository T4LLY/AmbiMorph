mod scalar;

pub use scalar::{ParameterSpec, SCALARS, ScalarId, Unit, ValueError};

pub const MAX_CHAINS: usize = 16;
pub const MAX_MODULES_PER_CHAIN: usize = 16;
pub const MAX_FX_INSTANCES: usize = 256;
pub const MAX_DECAY_POINTS: usize = 8;
pub const MAX_REFLECTION_TAPS: usize = 128;
pub const MAX_REFLECTION_ORDER: usize = 3;
pub const MAX_OLD_NETWORKS: usize = 1;
pub const MAX_RT60_SECONDS: f32 = 120.0;
pub const DEFAULT_SMOOTHING_MS: f32 = 20.0;
pub const LOCAL_TRANSITION_MS: f32 = 50.0;
pub const MODULATION_CONTROL_HZ: u32 = 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelayLines {
    Four,
    #[default]
    Eight,
    Sixteen,
}

impl DelayLines {
    pub const fn count(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Eight => 8,
            Self::Sixteen => 16,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffusionEngine {
    #[default]
    Matrix,
    AllPass,
    Scattering,
}
