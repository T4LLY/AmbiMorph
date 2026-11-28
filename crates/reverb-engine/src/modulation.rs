//! Bounded, shared control-rate modulation outside feedback loops.
use crate::chains::ChainAssignments;
use reverb_core::modulation::{Source, Waveform};
use reverb_effects::StereoParameter;
use reverb_parameters::{MAX_MODULES_PER_CHAIN, MODULATION_CONTROL_HZ};
use serde::{Deserialize, Serialize};

pub const MAX_SOURCES: usize = 8;
pub const MAX_ROUTES: usize = 32;
const SLOT_STRIDE: usize = 1 + StereoParameter::COUNT;
const STRIDE: usize = 1 + MAX_MODULES_PER_CHAIN * SLOT_STRIDE;
const TARGETS: usize = 3 + 3 * STRIDE;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxPath {
    Pre,
    Post,
    Parallel,
}

impl FxPath {
    pub const ALL: [Self; 3] = [Self::Pre, Self::Post, Self::Parallel];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pre => "Pre FX",
            Self::Post => "Post FX",
            Self::Parallel => "Parallel FX",
        }
    }
    const fn offset(self) -> usize {
        3 + self as usize * STRIDE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    WetInput,
    WetOutput,
    WetWidth,
    ChainMix(FxPath),
    ModuleMix {
        path: FxPath,
        slot: usize,
    },
    ModuleParameter {
        path: FxPath,
        slot: usize,
        parameter: StereoParameter,
    },
}

impl Target {
    fn index(self) -> Option<usize> {
        match self {
            Self::WetInput => Some(0),
            Self::WetOutput => Some(1),
            Self::WetWidth => Some(2),
            Self::ChainMix(path) => Some(path.offset()),
            Self::ModuleMix { path, slot } if slot < MAX_MODULES_PER_CHAIN => {
                Some(path.offset() + slot * SLOT_STRIDE + 1)
            }
            Self::ModuleParameter {
                path,
                slot,
                parameter,
            } if slot < MAX_MODULES_PER_CHAIN => {
                Some(path.offset() + slot * SLOT_STRIDE + 2 + parameter.index())
            }
            Self::ModuleMix { .. } | Self::ModuleParameter { .. } => None,
        }
    }
    pub fn name(self) -> String {
        match self {
            Self::WetInput => "Wet input gain".into(),
            Self::WetOutput => "Wet output gain".into(),
            Self::WetWidth => "Wet width multiplier".into(),
            Self::ChainMix(path) => format!("{} chain mix", path.name()),
            Self::ModuleMix { path, slot } => {
                format!("{} slot {} mix", path.name(), slot.saturating_add(1))
            }
            Self::ModuleParameter {
                path,
                slot,
                parameter,
            } => format!(
                "{} slot {} · {}",
                path.name(),
                slot.saturating_add(1),
                parameter.name()
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceConfig {
    pub waveform: Waveform,
    pub rate_hz: f32,
    pub seed: u64,
    pub tempo_sync: bool,
    pub beats_per_cycle: f32,
    pub attack_seconds: f32,
    pub release_seconds: f32,
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            waveform: Waveform::Sine,
            rate_hz: 0.2,
            seed: 42,
            tempo_sync: false,
            beats_per_cycle: 4.0,
            attack_seconds: 0.02,
            release_seconds: 0.2,
        }
    }
}

impl SourceConfig {
    fn prepare(self, hz: f32) -> Option<Source> {
        if !(0.0625..=64.0).contains(&self.beats_per_cycle)
            || !(0.001..=10.0).contains(&self.attack_seconds)
            || !(0.001..=10.0).contains(&self.release_seconds)
        {
            return None;
        }
        Source::new(
            self.waveform,
            self.rate_hz,
            hz,
            self.seed,
            self.attack_seconds,
            self.release_seconds,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub source: usize,
    pub target: Target,
    /// Signed fraction of the target's unit span (gain/width ratio or mix).
    pub depth: f32,
    pub bypass: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModulationConfig {
    pub sources: Vec<SourceConfig>,
    pub routes: Vec<Route>,
}

impl ModulationConfig {
    pub fn is_empty(&self) -> bool {
        self.sources.is_empty() && self.routes.is_empty()
    }
    pub fn remove_source(&mut self, index: usize) {
        if index >= self.sources.len() {
            return;
        }
        self.sources.remove(index);
        self.routes.retain(|route| route.source != index);
        for route in &mut self.routes {
            if route.source > index {
                route.source -= 1;
            }
        }
    }
    pub fn target_available(&self, chains: &ChainAssignments, target: Target) -> bool {
        let path = match target {
            Target::WetInput | Target::WetOutput | Target::WetWidth => return true,
            Target::ChainMix(path)
            | Target::ModuleMix { path, .. }
            | Target::ModuleParameter { path, .. } => path,
        };
        let assignment = match path {
            FxPath::Pre => chains.pre,
            FxPath::Post => chains.post,
            FxPath::Parallel => chains.parallel,
        };
        let Some(chain) = assignment.and_then(|i| chains.definitions.get(i)) else {
            return false;
        };
        if chain.bypass || (chain.mix == 0.0 && !self.targets(Target::ChainMix(path))) {
            return false;
        }
        match target {
            Target::ChainMix(_) => chain.modules.iter().enumerate().any(|(slot, m)| {
                !m.bypass && (m.mix > 0.0 || self.targets(Target::ModuleMix { path, slot }))
            }),
            Target::ModuleMix { slot, .. } => chain.modules.get(slot).is_some_and(|m| !m.bypass),
            Target::ModuleParameter {
                slot, parameter, ..
            } => chain.modules.get(slot).is_some_and(|m| {
                !m.bypass
                    && (m.mix > 0.0 || self.targets(Target::ModuleMix { path, slot }))
                    && StereoParameter::for_effect(&m.effect).contains(&parameter)
            }),
            _ => false,
        }
    }

    pub fn targets(&self, target: Target) -> bool {
        self.routes
            .iter()
            .any(|r| !r.bypass && r.depth != 0.0 && r.target == target)
    }
}

#[derive(Debug)]
struct ActiveSource {
    config: SourceConfig,
    source: Source,
    value: f32,
    used: bool,
}

/// All allocations are in prepare. Reset reconstructs only inline source state.
#[derive(Debug)]
pub(crate) struct Modulator {
    sources: Vec<ActiveSource>,
    routes: Vec<(usize, usize, f32)>,
    previous: [f32; TARGETS],
    next: [f32; TARGETS],
    interval: u32,
    elapsed: u32,
    control_hz: f32,
    peak: f32,
    tempo: Option<f32>,
}

impl Modulator {
    pub(crate) fn prepare(
        config: &ModulationConfig,
        chains: &ChainAssignments,
        rate: f32,
    ) -> Result<Option<Self>, String> {
        if config.sources.len() > MAX_SOURCES || config.routes.len() > MAX_ROUTES {
            return Err("Modulation source or route limit exceeded".into());
        }
        let interval = (rate / MODULATION_CONTROL_HZ as f32).round() as u32;
        let control_hz = rate / interval as f32;
        let mut sources = Vec::with_capacity(config.sources.len());
        for &config in &config.sources {
            sources.push(ActiveSource {
                source: config
                    .prepare(control_hz)
                    .ok_or("Invalid modulation source")?,
                config,
                value: 0.0,
                used: false,
            });
        }
        let mut routes = Vec::with_capacity(config.routes.len());
        for route in &config.routes {
            let source = sources
                .get_mut(route.source)
                .ok_or("Invalid modulation source index")?;
            let target = route.target.index().ok_or("Invalid modulation target")?;
            if !(-1.0..=1.0).contains(&route.depth) {
                return Err("Invalid modulation depth".into());
            }
            if !route.bypass && route.depth != 0.0 && config.target_available(chains, route.target)
            {
                source.used = true;
                routes.push((route.source, target, route.depth));
            }
        }
        if routes.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            sources,
            routes,
            previous: [0.0; TARGETS],
            next: [0.0; TARGETS],
            interval,
            elapsed: interval,
            control_hz,
            peak: 0.0,
            tempo: None,
        }))
    }

    pub(crate) fn set_tempo(&mut self, tempo: Option<f32>) {
        if self.tempo == tempo {
            return;
        }
        self.tempo = tempo;
        for active in &mut self.sources {
            if active.used && active.config.tempo_sync {
                // Free-run while stopped; invalid or missing tempo falls back to Hz.
                if !tempo
                    .is_some_and(|bpm| active.source.set_tempo(bpm, active.config.beats_per_cycle))
                {
                    active.source.set_rate(active.config.rate_hz);
                }
            }
        }
    }

    pub(crate) fn reset(&mut self) {
        for active in &mut self.sources {
            active.source = active
                .config
                .prepare(self.control_hz)
                .expect("validated source");
            active.value = 0.0;
        }
        let tempo = self.tempo.take();
        self.set_tempo(tempo);
        self.previous.fill(0.0);
        self.next.fill(0.0);
        self.elapsed = self.interval;
        self.peak = 0.0;
    }

    pub(crate) fn advance(&mut self, input: [f32; 2], depth: f32) -> Frame<'_> {
        if self.elapsed == self.interval {
            self.previous = self.next;
            self.next.fill(0.0);
            for active in &mut self.sources {
                if active.used {
                    active.value = active.source.tick(self.peak);
                }
            }
            for &(source, target, amount) in &self.routes {
                self.next[target] += self.sources[source].value * amount;
            }
            self.elapsed = 0;
            self.peak = 0.0;
        }
        self.peak = self.peak.max(input[0].abs()).max(input[1].abs());
        self.elapsed += 1;
        Frame {
            previous: &self.previous,
            next: &self.next,
            t: self.elapsed as f32 / self.interval as f32,
            depth,
        }
    }

    /// Last control-tick source values, before route and master depth.
    pub(crate) fn source_values(&self) -> [Option<f32>; MAX_SOURCES] {
        std::array::from_fn(|i| self.sources.get(i).filter(|s| s.used).map(|s| s.value))
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.sources.capacity() * std::mem::size_of::<ActiveSource>()
            + self.routes.capacity() * std::mem::size_of::<(usize, usize, f32)>()
    }
}

pub(crate) struct Frame<'a> {
    previous: &'a [f32; TARGETS],
    next: &'a [f32; TARGETS],
    t: f32,
    depth: f32,
}

impl Frame<'_> {
    pub(crate) fn offset(&self, target: Target) -> f32 {
        let i = target.index().expect("valid internal target");
        (self.previous[i] + (self.next[i] - self.previous[i]) * self.t) * self.depth
    }
}

pub(crate) fn offset(frame: Option<&Frame<'_>>, target: Target) -> f32 {
    frame.map_or(0.0, |f| f.offset(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(source: usize, target: Target, depth: f32) -> Route {
        Route {
            source,
            target,
            depth,
            bypass: false,
        }
    }

    fn prepare(config: &ModulationConfig, rate: f32) -> Modulator {
        Modulator::prepare(config, &ChainAssignments::default(), rate)
            .unwrap()
            .unwrap()
    }

    #[test]
    fn shared_sources_interpolate_and_idle_sources_are_not_ticked() {
        let config = ModulationConfig {
            sources: vec![
                SourceConfig {
                    rate_hz: 2.0,
                    ..SourceConfig::default()
                };
                2
            ],
            routes: vec![
                route(0, Target::WetInput, 0.5),
                route(0, Target::WetWidth, -1.0),
            ],
        };
        for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
            let mut bank = prepare(&config, rate);
            let mut previous = 0.0;
            let mut peak = 0.0_f32;
            for _ in 0..(rate as usize / 2) {
                let frame = bank.advance([0.0; 2], 1.0);
                let a = frame.offset(Target::WetInput);
                let b = frame.offset(Target::WetWidth);
                assert!((2.0 * a + b).abs() < 1e-6);
                assert!((a - previous).abs() < 0.01);
                peak = peak.max(a.abs());
                previous = a;
            }
            assert!(peak > 0.49);
            assert!(!bank.sources[1].used);
            assert_eq!(bank.sources[1].value, 0.0);
        }
    }

    #[test]
    fn tempo_sync_reset_and_fallback_are_reproducible() {
        let config = ModulationConfig {
            sources: vec![SourceConfig {
                rate_hz: 1.0,
                tempo_sync: true,
                beats_per_cycle: 1.0,
                ..SourceConfig::default()
            }],
            routes: vec![route(0, Target::WetOutput, 1.0)],
        };
        let mut bank = prepare(&config, 48_000.0);
        bank.set_tempo(Some(120.0));
        let capture = |bank: &mut Modulator| -> Vec<f32> {
            (0..24_000)
                .map(|_| bank.advance([0.0; 2], 1.0).offset(Target::WetOutput))
                .collect()
        };
        let synced = capture(&mut bank);
        assert!(synced[6_000] > 0.99);
        assert!(synced[18_000] < -0.99);
        bank.reset();
        assert_eq!(capture(&mut bank), synced);
        bank.set_tempo(None);
        bank.reset();
        let free = capture(&mut bank);
        assert!(free[12_000] > 0.99);
        assert!(free[23_999].abs() < 0.03);
        bank.set_tempo(Some(1.0e9));
        bank.reset();
        assert_eq!(capture(&mut bank), free);
    }

    #[test]
    fn envelope_tracks_interval_peaks_and_depth_zero_is_neutral() {
        let config = ModulationConfig {
            sources: vec![SourceConfig {
                waveform: Waveform::Envelope,
                attack_seconds: 0.01,
                release_seconds: 0.02,
                ..SourceConfig::default()
            }],
            routes: vec![route(0, Target::WetOutput, 1.0)],
        };
        let mut bank = prepare(&config, 48_000.0);
        for i in 0..4_800 {
            let peak = if i % 48 == 17 { 1.0 } else { 0.0 };
            bank.advance([peak, 0.0], 1.0);
        }
        assert!(bank.advance([0.0; 2], 1.0).offset(Target::WetOutput) > 0.99);
        assert_eq!(bank.advance([0.0; 2], 0.0).offset(Target::WetOutput), 0.0);
        for _ in 0..9_600 {
            bank.advance([0.0; 2], 1.0);
        }
        assert!(bank.advance([0.0; 2], 1.0).offset(Target::WetOutput) < 0.001);
    }

    #[test]
    fn invalid_and_dormant_routes_and_source_removal() {
        let mut config = ModulationConfig {
            sources: vec![SourceConfig::default(); 2],
            routes: vec![route(1, Target::ChainMix(FxPath::Post), 0.5)],
        };
        let chains = ChainAssignments::default();
        assert!(
            Modulator::prepare(&config, &chains, 48_000.0)
                .unwrap()
                .is_none()
        );
        config.routes[0].target = Target::ModuleMix {
            path: FxPath::Post,
            slot: MAX_MODULES_PER_CHAIN,
        };
        assert!(Modulator::prepare(&config, &chains, 48_000.0).is_err());
        config.routes[0].target = Target::WetWidth;
        config.routes[0].depth = f32::NAN;
        assert!(Modulator::prepare(&config, &chains, 48_000.0).is_err());
        config.routes[0].depth = 0.5;
        config.remove_source(0);
        assert_eq!(config.routes[0].source, 0);
        config.remove_source(0);
        assert!(config.is_empty());
    }
}
