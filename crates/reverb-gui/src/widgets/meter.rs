//! Transition stage labels shown in the status bar and Performance page.

pub(crate) fn transition_name(stage: u32) -> &'static str {
    match stage {
        1 => "Old tail held",
        2 => "Graph crossfade",
        3 => "Line FX crossfade",
        _ => "Idle",
    }
}
