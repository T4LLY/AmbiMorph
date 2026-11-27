//! Both reflection generators feed the same prepared stereo tap reader.
use crate::delay::Random;
use reverb_parameters::MAX_REFLECTION_TAPS;

#[derive(Clone, Copy, Debug)]
pub struct Tap {
    pub samples: usize,
    // Input-to-output coefficient matrix, [output][input].
    pub gain: [[f32; 2]; 2],
}

#[derive(Clone, Debug)]
pub enum ReflectionConfig {
    Off,
    MultiTap { taps: Vec<Tap>, late_send: f32 },
    Geometric { taps: Vec<Tap>, late_send: f32 },
}

/// Explicit experimental multi-tap generator. No implicit room preset.
pub fn multi_taps(
    seed: u64,
    count: usize,
    first: usize,
    last: usize,
    absorption: f32,
    width: f32,
) -> Option<Vec<Tap>> {
    if count == 0
        || count > MAX_REFLECTION_TAPS
        || first == 0
        || first > last
        || !(0.0..=1.0).contains(&absorption)
        || !(0.0..=1.0).contains(&width)
    {
        return None;
    }
    let mut rng = Random(seed);
    let mut taps = Vec::with_capacity(count);
    for i in 0..count {
        let t = (i as f32 + rng.unit()) / count as f32;
        let samples = first + ((last - first) as f32 * t).round() as usize;
        let gain = (1.0 - absorption * t) / count as f32;
        let pan = rng.unit() * width;
        taps.push(Tap {
            samples,
            gain: [
                [gain * (1.0 - pan), gain * pan],
                [gain * pan, gain * (1.0 - pan)],
            ],
        });
    }
    Some(taps)
}

/// First-order rectangular image sources. Geometry and speed of sound are
/// supplied explicitly; higher orders and final room model remain pending.
pub fn first_order_images(
    rate: f32,
    room: [f32; 3],
    sources: [[f32; 3]; 2],
    receivers: [[f32; 3]; 2],
    wall: [f32; 6],
    speed: f32,
) -> Option<Vec<Tap>> {
    if !(44_100.0..=192_000.0).contains(&rate)
        || !speed.is_finite()
        || speed <= 0.0
        || !room.iter().all(|v| v.is_finite() && *v > 0.0)
        || !wall.iter().all(|v| (0.0..=1.0).contains(v))
        || !sources
            .iter()
            .chain(&receivers)
            .all(|p| p.iter().zip(room).all(|(&v, r)| (0.0..=r).contains(&v)))
    {
        return None;
    }
    let mut taps = Vec::new();
    for (input, source) in sources.iter().enumerate() {
        for (output, receiver) in receivers.iter().enumerate() {
            for axis in 0..3 {
                for side in 0..2 {
                    let mut image = *source;
                    image[axis] = if side == 0 {
                        -source[axis]
                    } else {
                        2.0 * room[axis] - source[axis]
                    };
                    let distance = image
                        .iter()
                        .zip(receiver)
                        .map(|(a, b)| (a - b).powi(2))
                        .sum::<f32>()
                        .sqrt();
                    let delay = distance / speed * rate;
                    if !delay.is_finite() || delay > rate {
                        return None;
                    }
                    let mut gain = [[0.0; 2]; 2];
                    gain[output][input] = wall[axis * 2 + side] / (1.0 + distance);
                    taps.push(Tap {
                        samples: (delay.round() as usize).max(1),
                        gain,
                    });
                }
            }
        }
    }
    Some(taps)
}

#[derive(Debug)]
pub(crate) struct Reflections {
    taps: Vec<Tap>,
    history: Vec<[f32; 2]>,
    pos: usize,
    pub(crate) late_send: f32,
}
impl Reflections {
    pub(crate) fn new(config: &ReflectionConfig, rate: f32) -> Option<Self> {
        let (taps, late_send) = match config {
            ReflectionConfig::Off => (&[][..], 0.0),
            ReflectionConfig::MultiTap { taps, late_send }
            | ReflectionConfig::Geometric { taps, late_send } => (taps.as_slice(), *late_send),
        };
        if taps.len() > MAX_REFLECTION_TAPS
            || !(0.0..=1.0).contains(&late_send)
            || taps.iter().any(|t| {
                t.samples == 0
                    || t.samples > rate as usize
                    || !t.gain.iter().flatten().all(|v| (-1.0..=1.0).contains(v))
            })
        {
            return None;
        }
        let size = taps.iter().map(|t| t.samples).max().map_or(0, |n| n + 1);
        Some(Self {
            taps: taps.to_vec(),
            history: vec![[0.0; 2]; size],
            pos: 0,
            late_send,
        })
    }
    pub(crate) fn tick(&mut self, x: [f32; 2]) -> [f32; 2] {
        if self.taps.is_empty() {
            return [0.0; 2];
        }
        self.history[self.pos] = x;
        let mut out = [0.0; 2];
        for tap in &self.taps {
            let v =
                self.history[(self.pos + self.history.len() - tap.samples) % self.history.len()];
            for (dst, g) in out.iter_mut().zip(tap.gain) {
                *dst += v[0] * g[0] + v[1] * g[1];
            }
        }
        self.pos = (self.pos + 1) % self.history.len();
        out
    }
    pub(crate) fn reset(&mut self) {
        self.history.fill([0.0; 2]);
        self.pos = 0;
    }
}
