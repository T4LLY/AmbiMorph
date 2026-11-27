//! Offline, explicitly bounded IR experiments. These APIs do not run in the
//! audio callback and do not select product defaults.
mod bands;
mod edit;
mod generate;
mod geometry;
mod morph;
mod time_stretch;
mod work;

pub use bands::{BandDecay, BandMeasurement, DecayAnalysis, analyze, edit_band_gain, edit_decay};
pub use edit::{Edit, EditRecipe, Stretch, render_edits, waveform};
pub use generate::{NoiseBand, Procedural, Reflection, generate_procedural};
pub use geometry::{Receiver, Room, Wall, generate_room};
pub use morph::{Alignment, morph};
pub use time_stretch::PitchPreservingStretch;
pub use work::{Job, JobControl, Limits, OfflineError};

/// Version of the candidate algorithms, independent of the product version.
pub const ALGORITHM_VERSION: u32 = 1;
