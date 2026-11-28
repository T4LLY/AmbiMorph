//! Offline state stress. Timings exclude graph preparation and reclamation.
use super::stimulus;
use crate::load::FullLoad;
use reverb_core::audio::PrepareSpec;
use reverb_core::freeze::{FreezeMode, FreezeSettings};
use reverb_engine::{Reverb, preview::preview_config, transition::PreparedWet};
use reverb_parameters::{DelayLines, DiffusionEngine};
use std::time::Instant;

pub(super) fn run(spec: PrepareSpec, seconds: u32) -> usize {
    (!freeze(spec, seconds, FreezeMode::Static)) as usize
        + (!freeze(spec, seconds, FreezeMode::Dynamic)) as usize
        + (!transitions(spec, seconds)) as usize
}

fn freeze_settings(mode: FreezeMode) -> FreezeSettings {
    FreezeSettings {
        mode,
        input_blend: 0.0,
        leakage: 0.0,
        evolution: 0.0001,
        max_restore_gain: 1.0,
        transition_samples: 128,
    }
}

fn freeze(spec: PrepareSpec, seconds: u32, mode: FreezeMode) -> bool {
    let config = preview_config(spec, DelayLines::Eight, DiffusionEngine::Matrix).unwrap();
    let mut engine = Reverb::prepare(spec, &config, 100.0).unwrap();
    let rate = spec.sample_rate() as usize;
    for i in 0..rate / 4 {
        let [l, r] = stimulus(i, rate);
        engine.process_frame(l, r);
    }
    if engine.set_freeze(freeze_settings(mode)).is_err() {
        eprintln!("Freeze/{mode:?}: could not enter freeze");
        return false;
    }
    for _ in 0..128 {
        engine.process_frame(0.0, 0.0);
    }
    let before = engine.network().stored_main_energy();
    let mut valid = before.is_finite() && before > 0.0;
    let frames = rate * seconds as usize;
    for _ in 0..frames {
        let out = engine.process_frame(0.1, -0.1);
        valid &= out.iter().all(|x| x.is_finite());
    }
    let after = engine.network().stored_main_energy();
    valid &= after.is_finite() && after > 0.0 && !engine.faulted();
    valid &= engine.set_freeze(freeze_settings(FreezeMode::Off)).is_ok();
    for _ in 0..rate {
        valid &= engine.process_frame(0.0, 0.0).iter().all(|x| x.is_finite());
    }
    valid &= !engine.freeze_active() && !engine.faulted();
    // Drift is evidence only: long-duration acceptance bounds are not approved.
    eprintln!(
        "Freeze/{mode:?}: frames={frames}, energy_before={before}, energy_after={after}, ratio={}, valid={valid}",
        after / before
    );
    valid
}

fn transitions(spec: PrepareSpec, seconds: u32) -> bool {
    let a = preview_config(spec, DelayLines::Sixteen, DiffusionEngine::Matrix).unwrap();
    let b = preview_config(spec, DelayLines::Eight, DiffusionEngine::Scattering).unwrap();
    let mut engine = Reverb::prepare(spec, &a, 100.0).unwrap();
    let rate = spec.sample_rate() as usize;
    let block = spec.max_block_size();
    let frames = rate * seconds as usize;
    let mut load = FullLoad::new(frames.div_ceil(block), rate as u32);
    let mut valid = true;
    let mut swaps = 0;
    let mut peak = 0.0_f32;
    let mut next_at = 0;
    let mut target_b = true;
    for offset in (0..frames).step_by(block) {
        if offset >= next_at {
            let mut next =
                Some(PreparedWet::prepare(spec, if target_b { &b } else { &a }).unwrap());
            if engine.replace_wet(&mut next, (rate / 20) as u32) {
                swaps += 1;
                target_b = !target_b;
            } else {
                valid = false;
            }
            next_at += rate / 4;
        }
        let count = block.min(frames - offset);
        let start = Instant::now();
        for i in 0..count {
            let [l, r] = stimulus(offset + i, rate);
            let out = engine.process_frame(l, r);
            valid &= out.iter().all(|x| x.is_finite());
            peak = peak.max(out[0].abs()).max(out[1].abs());
        }
        load.end(start, count);
        valid &= !engine.faulted();
        // Dropping retired graphs here is intentional: this is the offline control side.
        drop(engine.reclaim_wet());
    }
    valid &= swaps > 0;
    let m = load.summary();
    eprintln!(
        "Transition stress: frames={frames}, swaps={swaps}, peak={peak}, mean_pct={:.6}, peak_pct={:.6}, p99_pct={:.6}, overloads={}, valid={valid}",
        m.mean * 100.0,
        m.peak * 100.0,
        m.p99 * 100.0,
        m.overloads
    );
    // Exercise non-finite input sanitization on the existing graph, not a fault injection into feedback.
    valid &= engine
        .process_frame(f32::NAN, f32::INFINITY)
        .iter()
        .all(|x| x.is_finite());
    valid &= !engine.faulted();
    valid
}

#[cfg(test)]
mod tests {
    use super::*;
    use reverb_core::audio::BusLayout;

    #[test]
    fn short_endurance_fixture_exercises_state_changes() {
        let spec = PrepareSpec::new(48_000.0, 128, BusLayout::StereoToStereo).unwrap();
        assert_eq!(run(spec, 1), 0);
    }
}
