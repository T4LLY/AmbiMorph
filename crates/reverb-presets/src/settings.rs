//! Persisted control-side settings. No runtime DSP buffers or host objects.
use reverb_core::audio::PrepareSpec;
use reverb_core::decay::DecayCurve;
use reverb_core::delay::{DelayLengths, DelayPlan, Distribution, MAX_LINES};
use reverb_core::diffusion::DiffusionConfig;
use reverb_core::module::ModuleDefinition;
use reverb_core::reflections::{ReflectionConfig, first_order_images, multi_taps};
use reverb_core::spatial::SpatialConfig;
use reverb_core::wet::SecondaryTankConfig;
use reverb_engine::chains::ChainAssignments;
use reverb_engine::live::{PreparedUpdate, UpdateKind};
use reverb_engine::modulation::ModulationConfig;
use reverb_engine::preview::preview_config;
use reverb_engine::transition::PreparedWet;
use reverb_hybrid::preview::PreviewConfig;
use reverb_parameters::{DelayLines, DiffusionEngine, MAX_CHAINS, MAX_MODULES_PER_CHAIN, ScalarId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DualTankSettings {
    pub seed: u64,
    pub size_ratio: f32,
    pub balance: f32,
}

impl Default for DualTankSettings {
    fn default() -> Self {
        Self {
            seed: 137,
            size_ratio: 1.4,
            balance: 0.5,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NetworkSettings {
    pub lines: DelayLines,
    pub engine: DiffusionEngine,
    pub generator_version: u32,
    pub delays: DelayPlan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_tank: Option<DualTankSettings>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reflections {
    Off,
    MultiTap,
    Geometric,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    schema_version: u32,
    pub network: NetworkSettings,
    pub decay: DecayCurve,
    pub spatial: SpatialConfig,
    pub chains: ChainAssignments,
    pub pre_delay_ms: f32,
    pub input_gain_db: f32,
    pub mix: f32,
    pub reflections: Reflections,
    pub late_send: f32,
    #[serde(default, skip_serializing_if = "ModulationConfig::is_empty")]
    pub modulation: ModulationConfig,
    /// Session audition is excluded from serialization unless explicitly embedded.
    #[serde(default, skip_serializing_if = "skip_hybrid")]
    pub hybrid: Option<Arc<PreviewConfig>>,
}

fn skip_hybrid(config: &Option<Arc<PreviewConfig>>) -> bool {
    config.as_ref().is_none_or(|config| !config.embed_in_state)
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 2,
            network: NetworkSettings {
                lines: DelayLines::Eight,
                engine: DiffusionEngine::Matrix,
                generator_version: DelayPlan::GENERATOR_VERSION,
                dual_tank: None,
                delays: DelayPlan {
                    seed: 42,
                    size: 1.0,
                    center_ms: 37.0,
                    spread: 0.85,
                    regularity: 0.35,
                    distribution: Distribution::Logarithmic,
                    manual_ms: [None; MAX_LINES],
                    locked: [false; MAX_LINES],
                },
            },
            decay: DecayCurve::flat(3.0),
            spatial: SpatialConfig::seeded(42, 1.0),
            chains: ChainAssignments::default(),
            pre_delay_ms: 0.0,
            input_gain_db: 0.0,
            mix: 30.0,
            reflections: Reflections::Off,
            late_send: 0.0,
            modulation: ModulationConfig::default(),
            hybrid: None,
        }
    }
}

impl NetworkSettings {
    pub fn resolved_plan(&self, rate: f32) -> Result<DelayPlan, String> {
        if self.generator_version != DelayPlan::GENERATOR_VERSION {
            return Err("Unsupported delay generator version".into());
        }
        let mut plan = self.delays.clone();
        for (lock, manual) in plan.locked.iter_mut().zip(plan.manual_ms) {
            *lock |= manual.is_some();
        }
        plan.regenerate(rate, self.lines)
            .map_err(|e| format!("Delay: {e:?}"))?;
        plan.locked = self.delays.locked;
        Ok(plan)
    }

    /// Tank B uses the generator controls but not Tank A's manual overrides.
    pub fn secondary_lengths(&self, rate: f32) -> Result<Option<DelayLengths>, String> {
        let Some(tank) = &self.dual_tank else {
            return Ok(None);
        };
        if !(0.5..=2.0).contains(&tank.size_ratio) || !(0.0..=1.0).contains(&tank.balance) {
            return Err("Invalid Dual Tank size ratio or balance".into());
        }
        let mut plan = self.delays.clone();
        plan.seed = tank.seed;
        plan.locked = [false; MAX_LINES];
        plan.manual_ms = [None; MAX_LINES];
        plan.regenerate(rate, self.lines)
            .map_err(|e| format!("Tank B delay: {e:?}"))?;
        let mut ms = [0.0; MAX_LINES];
        for (dst, src) in ms.iter_mut().zip(plan.manual_ms).take(self.lines.count()) {
            *dst = src.ok_or("Missing Tank B delay")? * tank.size_ratio;
        }
        DelayLengths::new(rate, self.lines, &ms[..self.lines.count()])
            .map(Some)
            .map_err(|e| format!("Tank B delay: {e:?}"))
    }

    pub fn regenerate(&mut self, rate: f32) -> Result<(), String> {
        self.delays
            .regenerate(rate, self.lines)
            .map_err(|e| format!("Delay: {e:?}"))?;
        Ok(())
    }
}

impl Settings {
    /// Compare persisted graph state independently of the output Mix scalar.
    pub fn same_graph(&self, other: &Self) -> bool {
        let Self {
            schema_version,
            network,
            decay,
            spatial,
            chains,
            pre_delay_ms,
            input_gain_db,
            mix: _,
            reflections,
            late_send,
            modulation,
            hybrid,
        } = self;
        *schema_version == other.schema_version
            && *network == other.network
            && *decay == other.decay
            && *spatial == other.spatial
            && *chains == other.chains
            && *pre_delay_ms == other.pre_delay_ms
            && *input_gain_db == other.input_gain_db
            && *reflections == other.reflections
            && *late_send == other.late_send
            && *modulation == other.modulation
            && *hybrid == other.hybrid
    }

    pub fn prepare_update(
        &self,
        previous: &Self,
        spec: PrepareSpec,
    ) -> Result<Box<PreparedUpdate>, String> {
        let mut base = self.clone();
        base.mix = previous.mix;
        base.chains = previous.chains.clone();
        let kind = if &base != previous
            || self.chains.external_changed(&previous.chains)
            || ((self.network.dual_tank.is_some() || self.hybrid.is_some())
                && self.chains != previous.chains)
        {
            UpdateKind::Graph(Some(self.prepare(spec)?))
        } else if self.chains != previous.chains {
            // Validate the whole candidate before committing any line edit.
            drop(self.prepare(spec)?);
            let mut chains = Box::new(std::array::from_fn(|_| None));
            for (i, prepared) in chains
                .iter_mut()
                .enumerate()
                .take(self.network.lines.count())
            {
                let before =
                    previous.chains.lines[i].and_then(|c| previous.chains.definitions.get(c));
                let after = self.chains.lines[i].and_then(|c| self.chains.definitions.get(c));
                if before != after {
                    *prepared = Some(Box::new(
                        self.chains
                            .prepare_line(spec, i)
                            .map_err(|e| format!("FX chain: {e:?}"))?,
                    ));
                }
            }
            UpdateKind::Chains(chains)
        } else {
            ScalarId::Mix
                .spec()
                .validate(self.mix, spec.sample_rate())
                .map_err(|e| format!("Mix: {e:?}"))?;
            UpdateKind::Mix
        };
        Ok(Box::new(PreparedUpdate {
            kind,
            mix: self.mix,
            applied: false,
            revision: 0,
            mix_token: 0,
        }))
    }

    /// Validation and preparation must never be called from process().
    /// Existing experimental generators are deliberately not final room models.
    pub fn prepare(&self, spec: PrepareSpec) -> Result<Box<PreparedWet>, String> {
        let mut wet = self.prepare_algorithmic(spec)?;
        if let Some(config) = &self.hybrid {
            config.install(spec, &mut wet)?;
        }
        Ok(wet)
    }

    pub fn prepare_algorithmic(&self, spec: PrepareSpec) -> Result<Box<PreparedWet>, String> {
        if self.schema_version != 2 {
            return Err("Unsupported settings schema".into());
        }
        let rate = spec.sample_rate();
        for (id, value) in [
            (ScalarId::Mix, self.mix),
            (ScalarId::PreDelay, self.pre_delay_ms),
            (ScalarId::InputGain, self.input_gain_db),
        ] {
            id.spec()
                .validate(value, rate)
                .map_err(|e| format!("{}: {e:?}", id.spec().name))?;
        }
        if self.chains.definitions.len() > MAX_CHAINS
            || !(0.0..=1.0).contains(&self.late_send)
            || self
                .chains
                .lines
                .iter()
                .chain([&self.chains.pre, &self.chains.post, &self.chains.parallel])
                .flatten()
                .any(|&i| i >= self.chains.definitions.len())
        {
            return Err("Invalid chain assignment or late send".into());
        }
        for chain in &self.chains.definitions {
            if chain.modules.len() > MAX_MODULES_PER_CHAIN || !(0.0..=1.0).contains(&chain.mix) {
                return Err("Invalid chain size or mix".into());
            }
            for slot in &chain.modules {
                if !(0.0..=1.0).contains(&slot.mix) {
                    return Err("Invalid module mix".into());
                }
                // Validate even unassigned/bypassed definitions before saving.
                if slot.effect.requires_stereo() {
                    drop(
                        reverb_effects::StereoEffect::prepare(&slot.effect, spec)
                            .map_err(|e| format!("{}: {e:?}", slot.effect.id()))?,
                    );
                } else {
                    drop(
                        slot.effect
                            .prepare(spec)
                            .map_err(|e| format!("{}: {e:?}", slot.effect.id()))?,
                    );
                }
            }
        }
        for index in self.chains.lines.iter().flatten() {
            if self.chains.definitions[*index]
                .modules
                .iter()
                .any(|m| m.effect.external_only())
            {
                return Err(
                    "Texture and high-cost FX require Pre, Post or Parallel (not Feedback)".into(),
                );
            }
        }
        let mut config = preview_config(spec, self.network.lines, self.network.engine)
            .map_err(|e| format!("Network: {e:?}"))?;
        config.network.lengths = self
            .network
            .resolved_plan(rate)?
            .lengths(rate, self.network.lines)
            .map_err(|e| format!("Delay: {e:?}"))?;
        if let DiffusionConfig::Scattering { seed, .. } = &mut config.network.diffusion {
            *seed = self.network.delays.seed;
        }
        config.network.decay = self.decay.clone();
        config.network.spatial = self.spatial.clone();
        if let (Some(tank), Some(lengths)) = (
            &self.network.dual_tank,
            self.network.secondary_lengths(rate)?,
        ) {
            let mut network = config.network.clone();
            network.lengths = lengths;
            if let DiffusionConfig::Scattering { seed, .. } = &mut network.diffusion {
                *seed = tank.seed;
            }
            config.secondary = Some(SecondaryTankConfig {
                network,
                balance: tank.balance,
            });
        }
        config.pre_delay_ms = self.pre_delay_ms;
        config.input_gain_db = self.input_gain_db;
        config.reflections = match self.reflections {
            Reflections::Off => ReflectionConfig::Off,
            Reflections::MultiTap => ReflectionConfig::MultiTap {
                taps: multi_taps(
                    self.network.delays.seed,
                    16,
                    (rate * 0.005) as usize,
                    (rate * 0.08) as usize,
                    0.5,
                    1.0,
                )
                .ok_or("Invalid reflection taps")?,
                late_send: self.late_send,
            },
            Reflections::Geometric => ReflectionConfig::Geometric {
                taps: first_order_images(
                    rate,
                    [6.0, 5.0, 3.0],
                    [[2.0, 2.0, 1.5], [2.2, 2.0, 1.5]],
                    [[3.0, 3.0, 1.5], [3.2, 3.0, 1.5]],
                    [0.6; 6],
                    343.0,
                )
                .ok_or("Invalid room")?,
                late_send: self.late_send,
            },
        };
        let mut wet =
            PreparedWet::prepare(spec, &config).map_err(|e| format!("Wet path: {e:?}"))?;
        self.chains
            .install(spec, wet.network_mut())
            .map_err(|e| format!("FX assignment: {e:?}"))?;
        if let Some(secondary) = wet.secondary_network_mut() {
            self.chains
                .install(spec, secondary)
                .map_err(|e| format!("Tank B FX assignment: {e:?}"))?;
        }
        wet.install_modulation(spec, &self.chains, &self.modulation)?;
        Ok(wet)
    }
}

impl reverb_hybrid::render::AlgorithmicSettings for Settings {
    fn prepare_algorithmic(&self, spec: PrepareSpec) -> Result<Box<PreparedWet>, String> {
        Settings::prepare_algorithmic(self, spec)
    }
}
