//! Fixed input/wet-output EQ; these sections are outside the feedback loop.
use crate::biquad::{Biquad, Coeff};
use crate::decay::{DecayPoint, Shape};

#[derive(Clone, Copy, Debug)]
pub struct EqBand {
    pub shape: Shape,
    pub frequency: f32,
    pub q: f32,
    pub gain_db: f32,
}

#[derive(Debug)]
pub(crate) struct StereoEq(Vec<[Biquad; 2]>);

impl StereoEq {
    pub(crate) fn prepare(bands: &[EqBand], rate: f32) -> Option<Self> {
        let mut sections = Vec::with_capacity(bands.len());
        for band in bands {
            if !(20.0..=20_000.0).contains(&band.frequency)
                || band.frequency >= rate * 0.5
                || !(0.1..=20.0).contains(&band.q)
                || !band.gain_db.is_finite()
            {
                return None;
            }
            let gain = 10.0_f64.powf(f64::from(band.gain_db) / 20.0);
            if !gain.is_finite() || gain <= 0.0 {
                return None;
            }
            if band.gain_db == 0.0 {
                continue;
            }
            let coefficients = Coeff::new(
                DecayPoint {
                    shape: band.shape,
                    frequency: band.frequency,
                    ratio: 1.0,
                    q: band.q,
                    bypass: false,
                },
                rate,
                gain,
            )?;
            sections.push([Biquad::new(coefficients), Biquad::new(coefficients)]);
        }
        Some(Self(sections))
    }

    pub(crate) fn process(&mut self, mut frame: [f32; 2]) -> [f32; 2] {
        for section in &mut self.0 {
            for (sample, filter) in frame.iter_mut().zip(section) {
                let value = filter.tick(*sample);
                if value.is_finite() {
                    *sample = value;
                } else {
                    filter.reset();
                    *sample = 0.0;
                }
            }
        }
        frame
    }

    pub(crate) fn reset(&mut self) {
        for section in &mut self.0 {
            section.iter_mut().for_each(Biquad::reset);
        }
    }
}
