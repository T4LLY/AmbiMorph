//! Shared editor widgets (design.md §4). They edit plain values and never
//! reach into DSP state.
pub(crate) mod decay_curve;
pub(crate) mod delay_lines;
pub(crate) mod favorite;
pub(crate) mod knob;
pub(crate) mod load_history;
pub(crate) mod meter;
pub(crate) mod parameter_field;
pub(crate) mod routing;
pub(crate) mod spatial_pad;
pub(crate) mod waveform;

pub(crate) use knob::{KNOB_WIDTH, Knob, Scale};
pub(crate) use parameter_field::{Field, caption, readout, top_row};
