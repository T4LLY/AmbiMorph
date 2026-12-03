//! One in-flight control transaction. All heap ownership is returned to the
//! worker, including the transaction envelope and superseded DSP state.
use crate::Reverb;
use crate::handoff::AudioHandoff;
use crate::transition::PreparedWet;
use reverb_core::chain::PreparedChain;
use reverb_core::delay::MAX_LINES;

pub enum UpdateKind {
    Graph(Option<Box<PreparedWet>>),
    Chains(Box<[Option<Box<PreparedChain>>; MAX_LINES]>),
    Mix,
}
pub struct PreparedUpdate {
    pub kind: UpdateKind,
    pub mix: f32,
    pub applied: bool,
    /// Opaque control-side revision and scalar publication token.
    pub revision: u64,
    pub mix_token: u64,
}

#[derive(Default)]
pub struct LiveEdit {
    in_flight: Option<Box<PreparedUpdate>>,
    mask: u16,
    graph: bool,
}
impl LiveEdit {
    /// Returns true when an update starts. The worker waits for retirement
    /// before producing the next transaction, so chain diffs never target a
    /// different graph from the one on which they were prepared.
    pub fn service(
        &mut self,
        engine: &mut Reverb,
        channel: &mut AudioHandoff<PreparedUpdate>,
        samples: u32,
        allow_start: bool,
    ) -> bool {
        self.service_with(
            engine,
            channel,
            samples,
            allow_start,
            |_| true,
            |engine, update| engine.set_mix(update.mix),
        )
    }

    /// The host checks the revision after taking ownership and publishes Mix
    /// separately. Superseded envelopes still retire through the worker.
    pub fn service_with(
        &mut self,
        engine: &mut Reverb,
        channel: &mut AudioHandoff<PreparedUpdate>,
        samples: u32,
        allow_start: bool,
        is_current: impl FnOnce(&PreparedUpdate) -> bool,
        on_applied: impl FnOnce(&mut Reverb, &PreparedUpdate),
    ) -> bool {
        if let Some(update) = &mut self.in_flight {
            match &mut update.kind {
                UpdateKind::Graph(wet) if self.graph => {
                    if let Some(old) = engine.reclaim_wet() {
                        *wet = Some(old);
                        self.graph = false;
                    }
                }
                UpdateKind::Chains(chains) if self.mask != 0 => {
                    let network = engine.network_mut();
                    for (i, chain) in chains.iter_mut().enumerate() {
                        let bit = 1_u16 << i;
                        if self.mask & bit != 0 {
                            if network.faulted() {
                                network.finish_faulted_chain_transition(i);
                            }
                            if let Some(old) = network.reclaim_chain(i) {
                                *chain = Some(old);
                                self.mask &= !bit;
                            }
                        }
                    }
                }
                _ => {}
            }
            if self.graph || self.mask != 0 || !channel.retirement_available() {
                return false;
            }
            if let Some(done) = self.in_flight.take()
                && let Err(done) = channel.try_retire(done)
            {
                self.in_flight = Some(done);
                return false;
            }
        }
        if !allow_start || !channel.retirement_available() || engine.freeze_active() {
            return false;
        }
        let Some(mut update) = channel.take_latest() else {
            return false;
        };
        if !is_current(&update) {
            self.in_flight = Some(update);
            return false;
        }
        let changed = match &mut update.kind {
            UpdateKind::Graph(wet) => {
                self.graph = engine.replace_wet(wet, samples);
                self.graph
            }
            UpdateKind::Chains(_) if engine.secondary_network().is_some() => false,
            UpdateKind::Chains(chains) => {
                let network = engine.network_mut();
                if network.faulted()
                    || samples == 0
                    || chains.iter().enumerate().any(|(i, c)| {
                        c.as_deref()
                            .is_some_and(|next| !network.can_replace_chain(i, next))
                    })
                {
                    false
                } else {
                    // Same rate and line count are guaranteed by the control
                    // transaction. No processing occurs between these swaps.
                    for (i, chain) in chains.iter_mut().enumerate() {
                        if chain.is_some() && network.replace_chain(i, chain, samples) {
                            self.mask |= 1_u16 << i;
                        }
                    }
                    true
                }
            }
            UpdateKind::Mix => true,
        };
        if changed {
            on_applied(engine, &update);
        }
        update.applied = changed;
        self.in_flight = Some(update);
        changed
    }
}
