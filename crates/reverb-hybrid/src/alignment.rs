//! Optional offline time/level estimate for the ER/Tail overlap, not a
//! frequency-dependent match or an acceptance test. No live graph is touched.
use crate::er_tail::frames;
use crate::preview::{OuterRoute, PreviewConfig};
use reverb_core::audio::{BusLayout, PrepareSpec};
use reverb_core::wet::WetPath;
use reverb_engine::Reverb;
use reverb_engine::transition::{PreparedWet, WetRouter};
use reverb_ir::offline::Job;

#[derive(Clone, Copy, Debug)]
pub struct AlignmentSuggestion {
    pub tail_delay_ms: u32,
    pub fdn_gain: f32,
}

#[derive(Debug)]
struct LateOnly;
impl WetRouter for LateOnly {
    fn process(&mut self, path: &mut WetPath, input: [f32; 2]) -> [f32; 2] {
        path.process_late_only(input)
    }
    fn reset(&mut self) {}
    fn buffer_bytes(&self) -> usize {
        0
    }
}

/// The prepare closure must produce a fresh algorithmic graph without shared
/// predelay, gain or external FX. Probe both inputs separately for stereo.
/// Use the unwindowed IR for the overlap RMS; the user specifies the onset
/// threshold (relative to measured peak) and maximum acceptable gain.
pub fn suggest(
    spec: PrepareSpec,
    config: &PreviewConfig,
    prepare: impl Fn() -> Result<Box<PreparedWet>, String>,
    onset_db: f32,
    max_gain: f32,
    job: &mut Job<'_>,
) -> Result<AlignmentSuggestion, String> {
    let OuterRoute::ErTail(er) = config.route else {
        return Err("Select ER/Tail first".into());
    };
    er.validate()?;
    if !onset_db.is_finite() || onset_db >= 0.0 || !max_gain.is_finite() || max_gain <= 0.0 {
        return Err("Specify a negative onset threshold and positive maximum gain".into());
    }
    let rate = spec.sample_rate() as u32;
    let end = frames(er.end_ms, rate)?;
    let start = end
        .checked_sub(frames(er.fade_ms, rate)?)
        .ok_or("Invalid overlap")?;
    if start == 0 || end > config.limits.max_ir_frames {
        return Err("The overlap must start after time zero and fit the frame limit".into());
    }
    // Validate the actual ER window/selection before estimating its alignment.
    {
        let mut wet = prepare()?;
        config.install(spec, &mut wet)?;
    }
    let mut ir = config.clone();
    ir.route = OuterRoute::IrOnly;
    ir.freeze_fdn = false;
    let capture = |late: bool, job: &mut Job<'_>| -> Result<Vec<f64>, String> {
        job.frames(end, 2).map_err(|e| format!("Probe: {e:?}"))?;
        let mut power = vec![0.0; end];
        let inputs = if spec.layout() == BusLayout::MonoToStereo {
            1
        } else {
            2
        };
        for channel in 0..inputs {
            job.step(1).map_err(|e| format!("Probe: {e:?}"))?;
            let mut wet = prepare()?;
            if late {
                wet.install_router(Box::new(LateOnly));
            } else {
                ir.install(spec, &mut wet)?;
            }
            let mut dsp =
                Reverb::from_prepared(spec, wet, 100.0).map_err(|e| format!("Probe: {e:?}"))?;
            for (i, sum) in power.iter_mut().enumerate() {
                job.step(1).map_err(|e| format!("Probe: {e:?}"))?;
                let x = if i != 0 {
                    [0.0; 2]
                } else if channel == 0 {
                    [1.0, 0.0]
                } else {
                    [0.0, 1.0]
                };
                let frame = dsp.process_frame(x[0], x[1]);
                if dsp.faulted() {
                    return Err("Probe DSP fault".into());
                }
                *sum += frame.into_iter().map(|v| f64::from(v).powi(2)).sum::<f64>();
            }
        }
        Ok(power)
    };
    let late = capture(true, job)?;
    let early = capture(false, job)?;
    let peak = late.iter().copied().fold(0.0_f64, f64::max);
    if peak <= 0.0 || !peak.is_finite() {
        return Err("No measurable FDN response".into());
    }
    let threshold = peak * 10.0_f64.powf(f64::from(onset_db) / 10.0);
    let onset = late
        .iter()
        .position(|p| *p > 0.0 && *p >= threshold)
        .ok_or("No measurable FDN onset")?;
    let delay = start
        .checked_sub(onset)
        .ok_or("FDN onset is later than the overlap; extend the ER window")?;
    let tail_delay_ms = (delay as f64 * 1000.0 / f64::from(rate)).round() as u32;
    let delay = frames(tail_delay_ms, rate)?;
    let er_power: f64 = early[start..end].iter().sum();
    let late_power: f64 = (start..end)
        .filter_map(|i| i.checked_sub(delay))
        .map(|i| late[i])
        .sum();
    let fdn_gain = (er_power / late_power).sqrt() as f32;
    if !fdn_gain.is_finite() || fdn_gain <= 0.0 || fdn_gain > max_gain {
        return Err("Unmeasurable overlap or gain exceeds the explicit limit".into());
    }
    Ok(AlignmentSuggestion {
        tail_delay_ms,
        fdn_gain,
    })
}
