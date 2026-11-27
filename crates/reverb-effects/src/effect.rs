//! Explicit experimental configurations. No product presets or host IDs are
//! invented here; the existing stable catalogue IDs remain unchanged.
use crate::block::{Block, Transform};
use crate::catalog::Effect;
use crate::filters::{FilterKind, Section};
use crate::moving::{FrequencyShift, Gate, ModDelay, Oscillator, Phaser};
use crate::time::{AllPass, Fir};
use reverb_core::audio::PrepareSpec;
use reverb_core::module::{
    FreezeCompatibility, GainEvidence, ModuleDefinition, ModuleParameter, PrepareError,
    PreparedInfo, PreparedModule,
};

// A true nested all-pass: its outer delay branch contains an inner lossless
// all-pass. The outer scattering junction is normalized so energy accounting
// remains valid even for nonzero inner state.
struct Nested {
    outer: crate::time::Ring,
    inner: AllPass,
    a: f32,
    b: f32,
}
impl Nested {
    fn tick(&mut self, x: f32) -> f32 {
        let d = self.inner.tick(self.outer.ago(self.outer.len()));
        let y = -self.a * x + self.b * d;
        self.outer.push(self.b * x + self.a * d);
        y
    }
    fn reset(&mut self) {
        self.outer.reset();
        self.inner.reset();
    }
    fn bytes(&self) -> usize {
        self.outer.len() * 4 + self.inner.bytes()
    }
}

enum State {
    AllPass(Vec<AllPass>),
    Nested(Nested),
    Fir(Fir),
    Filter(Section),
    Formant([Section; 2]),
    Phaser(Phaser),
    Delay(ModDelay),
    Shift(FrequencyShift),
    Ring(Oscillator),
    Saturation(f32),
    Gate(Gate),
    Block(Box<Block>),
}
struct Instance {
    state: State,
    info: PreparedInfo,
}
impl PreparedModule for Instance {
    fn info(&self) -> PreparedInfo {
        self.info
    }
    fn reset(&mut self) {
        match &mut self.state {
            State::AllPass(v) => v.iter_mut().for_each(AllPass::reset),
            State::Nested(v) => v.reset(),
            State::Fir(v) => v.reset(),
            State::Filter(v) => v.reset(),
            State::Formant(v) => v.iter_mut().for_each(Section::reset),
            State::Phaser(v) => v.reset(),
            State::Delay(v) => v.reset(),
            State::Shift(v) => v.reset(),
            State::Ring(v) => v.reset(),
            State::Saturation(_) => {}
            State::Gate(v) => v.reset(),
            State::Block(v) => v.reset(),
        }
    }
    fn process(&mut self, x: f32) -> f32 {
        if !x.is_finite() {
            return x;
        }
        let y = match &mut self.state {
            State::AllPass(v) => v.iter_mut().fold(x, |s, f| f.tick(s)),
            State::Nested(v) => v.tick(x),
            State::Fir(v) => v.tick(x),
            State::Filter(v) => v.tick(x),
            State::Formant(v) => 0.5 * v[0].tick(x) + 0.5 * v[1].tick(x),
            State::Phaser(v) => v.tick(x),
            State::Delay(v) => v.tick(x),
            State::Shift(v) => v.tick(x),
            State::Ring(v) => x * v.tick().0,
            // Soft clipping with unity small-signal slope; never boosts |x|.
            State::Saturation(d) => x / (1.0 + *d * x.abs()),
            State::Gate(v) => v.tick(x),
            State::Block(v) => v.tick(x),
        };
        if y.is_subnormal() { 0.0 } else { y }
    }
}

fn fixed(bound: f32) -> GainEvidence {
    GainEvidence::FixedLinearL2 { upper_bound: bound }
}
fn varying(bound: f32) -> GainEvidence {
    GainEvidence::TimeVaryingL2 { upper_bound: bound }
}
fn instance(
    state: State,
    evidence: GainEvidence,
    bytes: usize,
    delay: usize,
    freeze: FreezeCompatibility,
) -> Box<dyn PreparedModule> {
    Box::new(Instance {
        state,
        info: PreparedInfo {
            memory_bytes: bytes + std::mem::size_of::<Instance>(),
            internal_delay_samples: delay,
            additional_path_delay_samples: delay,
            gain_evidence: evidence,
            freeze,
            can_migrate_state: false,
        },
    })
}
impl ModuleDefinition for Effect {
    fn id(&self) -> &'static str {
        self.catalogue_id()
    }
    fn parameters(&self) -> &'static [ModuleParameter] {
        self.catalogue_parameters()
    }
    fn prepare(&self, spec: PrepareSpec) -> Result<Box<dyn PreparedModule>, PrepareError> {
        let rate = spec.sample_rate();
        let unsupported = FreezeCompatibility::Unsupported;
        let dynamic = FreezeCompatibility::DynamicOnly;
        let make = |s, g, b, d| Ok(instance(s, g, b, d, unsupported));
        match self {
            Self::Texture(t) => t.prepare(spec),
            Self::AllPass {
                samples,
                coefficient,
            } => {
                let v = AllPass::new(*samples, *coefficient, rate)?;
                let b = v.bytes();
                make(
                    State::AllPass(vec![v]),
                    fixed(1.0 + 1e-5),
                    b + std::mem::size_of::<AllPass>(),
                    0,
                )
            }
            Self::NestedAllPass {
                outer_samples,
                inner_samples,
                outer,
                inner,
            } => {
                if *outer_samples == 0
                    || *outer_samples > rate as usize
                    || !outer.is_finite()
                    || outer.abs() >= 1.0
                {
                    return Err(PrepareError::InvalidParameter);
                }
                let v = Nested {
                    outer: crate::time::Ring::new(*outer_samples),
                    inner: AllPass::new(*inner_samples, *inner, rate)?,
                    a: *outer,
                    b: (1.0 - outer * outer).sqrt(),
                };
                let b = v.bytes();
                make(State::Nested(v), fixed(1.0 + 1e-5), b, 0)
            }
            Self::Dispersion { sections } => {
                if sections.is_empty() || sections.len() > 16 {
                    return Err(PrepareError::InvalidParameter);
                }
                let v = sections
                    .iter()
                    .map(|&(d, a)| AllPass::new(d, a, rate))
                    .collect::<Result<Vec<_>, _>>()?;
                let b = v.iter().map(AllPass::bytes).sum::<usize>()
                    + v.capacity() * std::mem::size_of::<AllPass>();
                make(
                    State::AllPass(v),
                    fixed(1.0 + sections.len() as f32 * 1e-5),
                    b,
                    0,
                )
            }
            Self::VelvetDiffusion { taps } => {
                if taps.len() > 128 {
                    return Err(PrepareError::InvalidParameter);
                }
                let v = Fir::new(taps.clone(), rate)?;
                let b = v.bytes();
                let g = v.bound;
                make(State::Fir(v), fixed(g), b, 0)
            }
            Self::Filter { kind, hz, q, db } => {
                let v = Section::new(*kind, rate, *hz, *q, *db)?;
                let g = v.evidence();
                make(State::Filter(v), g, 0, 0)
            }
            Self::Formant {
                first_hz,
                second_hz,
                q,
            } => {
                let a = Section::new(FilterKind::Resonator, rate, *first_hz, *q, 0.0)?;
                let b = Section::new(FilterKind::Resonator, rate, *second_hz, *q, 0.0)?;
                let g = (a.bound + b.bound) * 0.5 * (1.0 + 1e-6);
                make(State::Formant([a, b]), fixed(g), 0, 0)
            }
            Self::Phaser {
                stages,
                center,
                depth,
                hz,
            } => {
                let v = Phaser::new(*stages, *center, *depth, *hz, rate)?;
                let b = v.bytes();
                make(State::Phaser(v), varying(1.0 + *stages as f32 * 1e-5), b, 0)
            }
            Self::DelayModulation {
                base_samples,
                depth_samples,
                hz,
            } => {
                let v = ModDelay::new(*base_samples, *depth_samples, *hz, rate)?;
                let b = v.bytes();
                let g = v.bound;
                make(
                    State::Delay(v),
                    varying(g),
                    b,
                    (*base_samples - *depth_samples).floor() as usize,
                )
            }
            Self::FrequencyShift { half_taps, hz } => {
                let v = FrequencyShift::new(*half_taps, *hz, rate)?;
                let b = v.bytes();
                let g = v.bound;
                let d = v.latency();
                make(State::Shift(v), varying(g), b, d)
            }
            Self::RingModulation { hz } => Ok(instance(
                State::Ring(Oscillator::new(*hz, rate)?),
                GainEvidence::SampleContractive,
                0,
                0,
                dynamic,
            )),
            Self::Saturation { drive } => {
                if !drive.is_finite() || *drive < 0.0 {
                    return Err(PrepareError::InvalidParameter);
                }
                Ok(instance(
                    State::Saturation(*drive),
                    GainEvidence::SampleContractive,
                    0,
                    0,
                    dynamic,
                ))
            }
            Self::EnvelopeGate { threshold, release } => Ok(instance(
                State::Gate(Gate::new(*threshold, *release)?),
                GainEvidence::SampleContractive,
                0,
                0,
                dynamic,
            )),
            Self::PitchShift { block, ratio } => {
                prepare_block(*block, Transform::Pitch(*ratio), rate)
            }
            Self::Granular {
                block,
                grain,
                ratio,
            } => prepare_block(
                *block,
                Transform::Granular {
                    ratio: *ratio,
                    grain: *grain,
                },
                rate,
            ),
            Self::Reverse { block } => prepare_block(*block, Transform::Reverse, rate),
            Self::SpectralShift { block, bins } => {
                prepare_block(*block, Transform::SpectralShift(*bins), rate)
            }
            Self::SpectralBlur { block, radius } => {
                prepare_block(*block, Transform::SpectralBlur(*radius), rate)
            }
            Self::HarmonicResonance {
                block,
                fundamental,
                amount,
            } => prepare_block(
                *block,
                Transform::Harmonic {
                    fundamental: *fundamental,
                    amount: *amount,
                },
                rate,
            ),
        }
    }
}
fn prepare_block(
    n: usize,
    t: Transform,
    rate: f32,
) -> Result<Box<dyn PreparedModule>, PrepareError> {
    let v = Block::new(n, t, rate)?;
    let b = v.bytes() + std::mem::size_of::<Block>();
    let d = v.latency();
    let g = v.bound;
    // Even a fixed block transform is periodically time-varying in sample time.
    Ok(instance(
        State::Block(Box::new(v)),
        varying(g),
        b,
        d,
        FreezeCompatibility::Unsupported,
    ))
}
