use reverb_convolution::{Convolver, Matrix, PrepareLimits};
use reverb_engine::handoff::{AudioHandoff, ControlHandoff, ownership_channel};
use reverb_hybrid::{DualIr, IrRoute, IrSlot, ServiceResult, SlotState};

const LIMITS: PrepareLimits = PrepareLimits {
    max_ir_frames: 4096,
    max_buffer_bytes: 4 * 1024 * 1024,
};
fn state(paths: Matrix<'_>) -> Box<SlotState> {
    Box::new(
        SlotState::convolution(
            Convolver::prepare_nonuniform(paths, &[8, 32, 128], LIMITS).unwrap(),
            1.0,
        )
        .unwrap(),
    )
}
fn install(
    slot: &mut IrSlot,
    graph: Box<SlotState>,
) -> (ControlHandoff<SlotState>, AudioHandoff<SlotState>) {
    let (mut control, mut audio) = ownership_channel();
    control.submit_latest(graph);
    assert_eq!(slot.service(&mut audio, 0), ServiceResult::Accepted);
    (control, audio)
}

#[test]
fn routing_is_exclusive_and_order_sensitive() {
    // A swaps the two channels. B scales L and R differently.
    for (route, expected) in [
        (IrRoute::AOnly, [3.0, 2.0]),
        (IrRoute::BOnly, [4.0, 12.0]),
        (IrRoute::Parallel, [7.0, 14.0]),
        (IrRoute::AThenB, [6.0, 8.0]),
        (IrRoute::BThenA, [12.0, 4.0]),
    ] {
        let mut dual = DualIr::new(route, LIMITS.max_buffer_bytes);
        let _a = install(
            dual.a_mut(),
            state(Matrix::true_stereo(&[], &[1.0], &[1.0], &[])),
        );
        let _b = install(dual.b_mut(), state(Matrix::stereo(&[2.0], &[4.0])));
        assert_eq!(dual.process_frame([2.0, 3.0]), expected);
    }
}

#[test]
fn editing_a_preserves_b_tail_and_retires_old_state() {
    let mut dual = DualIr::new(IrRoute::Parallel, LIMITS.max_buffer_bytes);
    let (mut tx, mut rx) = install(dual.a_mut(), state(Matrix::stereo(&[1.0], &[1.0])));
    let mut taps = vec![0.0; 65];
    taps[64] = 0.5;
    let _b = install(dual.b_mut(), state(Matrix::stereo(&taps, &taps)));
    assert_eq!(dual.process_frame([1.0, 1.0]), [1.0, 1.0]);
    tx.submit_latest(Box::new(SlotState::disabled()));
    assert_eq!(dual.a_mut().service(&mut rx, 16), ServiceResult::Accepted);
    assert_eq!(dual.a_mut().service(&mut rx, 16), ServiceResult::Busy);
    for _ in 1..64 {
        dual.process_frame([0.0; 2]);
    }
    let y = dual.process_frame([0.0; 2]);
    assert!((y[0] - 0.5).abs() < 1.0e-5);
    dual.a_mut().service(&mut rx, 16);
    assert!(tx.reclaim().is_some());
    assert_eq!(dual.a_mut().live_buffer_bytes(), 0);
}

#[test]
fn budget_rejection_keeps_the_active_graph() {
    let initial = state(Matrix::stereo(&[1.0], &[1.0]));
    let mut slot = IrSlot::new(initial.buffer_bytes());
    let (mut tx, mut rx) = install(&mut slot, initial);
    tx.submit_latest(state(Matrix::stereo(&[0.5], &[0.5])));
    assert_eq!(slot.service(&mut rx, 16), ServiceResult::RejectedBudget);
    assert!(tx.reclaim().is_some());
    assert_eq!(slot.process_frame([0.5; 2]), [0.5; 2]);
}
