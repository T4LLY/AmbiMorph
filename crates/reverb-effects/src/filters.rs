//! Fixed linear sections with conservative all-frequency gain bounds.
use reverb_core::biquad::FixedBiquad;
use reverb_core::module::{GainEvidence, PrepareError};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    LowPass,
    HighPass,
    LowShelf,
    HighShelf,
    Bell,
    Notch,
    Resonator,
}

pub(crate) struct Section {
    filter: FixedBiquad,
    pub(crate) bound: f32,
}

impl Section {
    pub(crate) fn new(
        kind: FilterKind,
        rate: f32,
        hz: f32,
        q: f32,
        db: f32,
    ) -> Result<Self, PrepareError> {
        if !(0.0..rate * 0.5).contains(&hz)
            || hz == 0.0
            || !q.is_finite()
            || q <= 0.0
            || !db.is_finite()
        {
            return Err(PrepareError::InvalidParameter);
        }
        if !matches!(
            kind,
            FilterKind::LowShelf | FilterKind::HighShelf | FilterKind::Bell
        ) && db != 0.0
        {
            return Err(PrepareError::InvalidParameter);
        }
        let w = std::f64::consts::TAU * f64::from(hz) / f64::from(rate);
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * f64::from(q));
        let g = 10.0_f64.powf(f64::from(db) / 40.0);
        let t = 2.0 * g.sqrt() * alpha;
        let standard = [1.0 + alpha, -2.0 * c, 1.0 - alpha];
        let (b, a) = match kind {
            FilterKind::LowPass => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], standard),
            FilterKind::HighPass => ([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], standard),
            FilterKind::Notch => ([1.0, -2.0 * c, 1.0], standard),
            FilterKind::Resonator => ([alpha, 0.0, -alpha], standard),
            FilterKind::Bell => (
                [1.0 + alpha * g, -2.0 * c, 1.0 - alpha * g],
                [1.0 + alpha / g, -2.0 * c, 1.0 - alpha / g],
            ),
            FilterKind::LowShelf => (
                [
                    g * ((g + 1.0) - (g - 1.0) * c + t),
                    2.0 * g * ((g - 1.0) - (g + 1.0) * c),
                    g * ((g + 1.0) - (g - 1.0) * c - t),
                ],
                [
                    (g + 1.0) + (g - 1.0) * c + t,
                    -2.0 * ((g - 1.0) + (g + 1.0) * c),
                    (g + 1.0) + (g - 1.0) * c - t,
                ],
            ),
            FilterKind::HighShelf => (
                [
                    g * ((g + 1.0) + (g - 1.0) * c + t),
                    -2.0 * g * ((g - 1.0) + (g + 1.0) * c),
                    g * ((g + 1.0) + (g - 1.0) * c - t),
                ],
                [
                    (g + 1.0) - (g - 1.0) * c + t,
                    2.0 * ((g - 1.0) - (g + 1.0) * c),
                    (g + 1.0) - (g - 1.0) * c - t,
                ],
            ),
        };
        let filter = FixedBiquad::prepare(b, a).ok_or(PrepareError::UnverifiedSafety)?;
        let bound = filter.upper_bound();
        Ok(Self { filter, bound })
    }
    pub(crate) fn reset(&mut self) {
        self.filter.reset();
    }
    pub(crate) fn tick(&mut self, x: f32) -> f32 {
        self.filter.process(x)
    }
    pub(crate) fn evidence(&self) -> GainEvidence {
        GainEvidence::FixedLinearL2 {
            upper_bound: self.bound,
        }
    }
}
