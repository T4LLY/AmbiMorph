//! Control-side chain definitions; each assigned line gets its own instance.
use reverb_core::audio::PrepareSpec;
use reverb_core::chain::{ModuleSlot, PreparedChain};
use reverb_core::delay::MAX_LINES;
use reverb_core::module::PrepareError;
use reverb_core::network::Network;
use reverb_effects::Effect;
use reverb_parameters::{MAX_CHAINS, MAX_MODULES_PER_CHAIN};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EffectSlot {
    pub effect: Effect,
    pub mix: f32,
    pub bypass: bool,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChainDefinition {
    pub modules: Vec<EffectSlot>,
    pub mix: f32,
    pub bypass: bool,
}
impl ChainDefinition {
    pub fn prepare_feedback(&self, spec: PrepareSpec) -> Result<PreparedChain, PrepareError> {
        if self.modules.iter().any(|m| m.effect.external_only()) {
            return Err(PrepareError::UnsupportedConfiguration);
        }
        self.prepare(spec)
    }

    pub fn prepare(&self, spec: PrepareSpec) -> Result<PreparedChain, PrepareError> {
        if self.modules.len() > MAX_MODULES_PER_CHAIN {
            return Err(PrepareError::InvalidParameter);
        }
        let slots: Vec<_> = self
            .modules
            .iter()
            .map(|m| ModuleSlot {
                definition: &m.effect,
                mix: m.mix,
                bypass: m.bypass,
            })
            .collect();
        PreparedChain::prepare(spec, &slots, self.mix, self.bypass)
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChainAssignments {
    pub definitions: Vec<ChainDefinition>,
    pub lines: [Option<usize>; MAX_LINES],
    #[serde(default)]
    pub pre: Option<usize>,
    #[serde(default)]
    pub post: Option<usize>,
    #[serde(default)]
    pub parallel: Option<usize>,
}
impl ChainAssignments {
    pub fn external_changed(&self, previous: &Self) -> bool {
        [
            (self.pre, previous.pre),
            (self.post, previous.post),
            (self.parallel, previous.parallel),
        ]
        .into_iter()
        .any(|(a, b)| {
            a != b
                || a.and_then(|i| self.definitions.get(i))
                    != b.and_then(|i| previous.definitions.get(i))
        })
    }

    pub fn prepare_line(
        &self,
        spec: PrepareSpec,
        line: usize,
    ) -> Result<PreparedChain, PrepareError> {
        if self.definitions.len() > MAX_CHAINS {
            return Err(PrepareError::InvalidParameter);
        }
        match self.lines.get(line).ok_or(PrepareError::InvalidParameter)? {
            Some(i) => self
                .definitions
                .get(*i)
                .ok_or(PrepareError::InvalidParameter)?
                .prepare_feedback(spec),
            None => PreparedChain::prepare(spec, &[], 1.0, false),
        }
    }
    /// Only call on a newly prepared network. All assigned chains are validated
    /// first; an invalid configuration never partially replaces the live graph.
    pub fn install(&self, spec: PrepareSpec, network: &mut Network) -> Result<(), PrepareError> {
        if !network.can_install_initial_chains(spec) {
            return Err(PrepareError::UnsupportedConfiguration);
        }
        let mut prepared = (0..network.line_count())
            .map(|i| self.prepare_line(spec, i))
            .collect::<Result<Vec<_>, _>>()?;
        for (i, chain) in prepared.drain(..).enumerate() {
            network
                .install_initial_chain(i, chain)
                .map_err(|_| PrepareError::UnsupportedConfiguration)?;
        }
        Ok(())
    }
}

/// Per-line consumer. Latest requests are coalesced on the control side;
/// retirement backpressure prevents an unbounded queue or audio-side Drop.
pub struct ChainEdit {
    line: usize,
    pending_retirement: Option<Box<PreparedChain>>,
}
impl ChainEdit {
    pub fn new(line: usize) -> Self {
        Self {
            line,
            pending_retirement: None,
        }
    }
    pub fn service(
        &mut self,
        network: &mut Network,
        channel: &mut crate::handoff::AudioHandoff<PreparedChain>,
        samples: u32,
    ) -> bool {
        if let Some(old) = self
            .pending_retirement
            .take()
            .or_else(|| network.reclaim_chain(self.line))
            && let Err(old) = channel.try_retire(old)
        {
            self.pending_retirement = Some(old);
            return false;
        }
        if network.chain_occupied(self.line) || !channel.retirement_available() {
            return false;
        }
        let mut next = channel.take_latest();
        let changed = network.replace_chain(self.line, &mut next, samples);
        if let Some(rejected) = next
            && let Err(rejected) = channel.try_retire(rejected)
        {
            self.pending_retirement = Some(rejected);
        }
        changed
    }
}
