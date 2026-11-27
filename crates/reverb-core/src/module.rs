use crate::audio::PrepareSpec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreezeCompatibility {
    Unverified,
    Unsupported,
    StaticOnly,
    DynamicOnly,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GainEvidence {
    Unverified,
    // A bound is valid only for the certified configuration and signal class.
    FixedLinearL2 { upper_bound: f32 },
    // Pointwise |y| <= |x|, with no stored signal energy.
    SampleContractive,
    // A uniform induced L2 bound for the full time-varying operator.
    TimeVaryingL2 { upper_bound: f32 },
    OtherVerifiedCondition { condition_id: &'static str },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterKind {
    Float,
    Integer,
    Boolean,
    Enumeration,
    Seed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModuleParameter {
    pub id: &'static str,
    pub kind: ParameterKind,
    pub unit: &'static str,
    pub numeric_range: Option<(f64, f64)>,
    pub modulation_allowed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreparedInfo {
    pub memory_bytes: usize,
    pub internal_delay_samples: usize,
    // Whether it affects host compensation is determined from the entire signal path.
    pub additional_path_delay_samples: usize,
    pub gain_evidence: GainEvidence,
    pub freeze: FreezeCompatibility,
    pub can_migrate_state: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareError {
    UnsupportedConfiguration,
    InvalidParameter,
    UnverifiedSafety,
    InsufficientMemory,
}

/// Control-thread construction; a prepared instance belongs to one line only.
pub trait ModuleDefinition {
    fn id(&self) -> &'static str;
    fn parameters(&self) -> &'static [ModuleParameter];
    fn prepare(&self, spec: PrepareSpec) -> Result<Box<dyn PreparedModule>, PrepareError>;
}

/// reset/process must not allocate, deallocate, block, lock or perform I/O.
/// Destruction and graph construction belong to the control thread.
pub trait PreparedModule: Send {
    fn info(&self) -> PreparedInfo;
    fn reset(&mut self);
    fn process(&mut self, sample: f32) -> f32;
}
