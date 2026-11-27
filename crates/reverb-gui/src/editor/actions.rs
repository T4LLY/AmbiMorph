//! Requests the editor returns to the host wrapper each frame.
use reverb_hybrid::preview::PreviewConfig;
use reverb_presets::Settings;
use std::sync::Arc;

/// Host-owned parameters the editor may operate through the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostParam {
    OutputGain,
    Bypass,
}

/// Automation gesture steps. The wrapper forwards them to the host's
/// parameter setter; the host's value remains the displayed truth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HostRequest {
    Begin(HostParam),
    SetOutputGain(f32),
    SetBypass(bool),
    End(HostParam),
}

pub struct Actions {
    /// Validated graph settings to write to the host state.
    pub settings: Option<Settings>,
    /// None: no request; Some(None): return to FDN; Some(Some): audition.
    pub hybrid: Option<Option<Arc<PreviewConfig>>>,
    pub freeze: u32,
    pub measure: bool,
    pub host: Vec<HostRequest>,
}

impl Actions {
    pub(crate) fn push_gesture(&mut self, param: HostParam, set: HostRequest) {
        self.host
            .extend([HostRequest::Begin(param), set, HostRequest::End(param)]);
    }
}
