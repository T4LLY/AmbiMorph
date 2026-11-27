# Phase 6 — implementation candidate (0.1.4)

## Scope and approval gate

The supplied repository HEAD is c16a60f. Both changes are active, not archived;
all old tasks remain unchecked. Phase 5 is reported finished by the user, but its
qualification data are not present in this snapshot. Do not archive or mark old
requirements complete on this evidence. Design section 9 still requires approval.
This patch implements a separately testable candidate; it does not establish
product defaults or enable convolution in the VST3. The existing host path is unchanged.

- 3 proposed crates added, no new third-party dependencies. Existing engine and
  plugin do not depend on them. The existing handoff is reused by the outer hybrid crate.
- Candidate FFT: in-tree scalar radix-2 Float32, forward unscaled/inverse 1/N.
  Direct head and uniform or nonuniform FFT stages; each size is caller-provided.
  Stage B covers taps [B, next_B), or [B, IR end) for the final stage. Zero extra
  samples mathematically; intentional leading silence remains. All stage work is
  currently performed on the corresponding block boundary; coincident boundaries
  may create high peak load. No production deadline guarantees or quality modes.
- Candidate WAV input: RIFF PCM8/16/24/32, IEEE float32 and compatible extensible
  variants. 1/2/4 channels, explicit index mapping, true stereo requires all four
  distinct channels. No default channel order, RF64 or compressed audio support.
  Max bytes/frames supplied by caller; invalid data rejected. Decoded content ID
  is FNV-1a 64-bit, not a cryptographic identifier; collision-resistant persistent
  asset IDs and storage/relink policy remain to be decided. Original retained by caller.
- Candidate SRC: offline zero-extended windowed sinc, cutoff min(1, target/source),
  caller-defined radius and max frames; no peak normalization. Explicit waveform
  or approximate impulse-area scaling. Boundary/aliasing quality not qualified.
- Candidate routing: A/B/parallel/A->B/B->A, fixed for a streaming instance;
  mono input uses left sample only, caller must choose a stereo mapping for a
  stereo serial link. Bypass is wet-only identity, disabled is zero. Slot gain
  explicit, no automatic gain normalization. Local replacement keeps B history
  if only A changes. New input only enters new state, old tail receives zeros
  and is linearly faded with caller-selected duration. This may truncate old
  tails or cause a level dip; not an approved production transition policy.
  Completed old state is reclaimed on the control side. Selected slot can be
  disabled to release its FFT resources. Nonselected slots are not processed;
  caller must leave them disabled or explicitly retire them. Route changes and
  full host bypass/PDC/Freeze rules belong to Phase 8. No DAW integration yet.
- Limits on FIR buffer memory are caller-specified conservative upper bounds
  (not allocator overhead); per-slot active+previous limit. Pending/retired and
  offline source memory need a product-wide budget. One pending/retired per
  handoff; control side must service retirement. Sleep after enough zero samples
  for FIR and padding history to drain. No guarantees for extreme amplitude or
  denormal overhead; nonfinite outputs are contained, not a full recovery policy.

## Verification / remaining work

- Added Rust reference, block-boundary, cross-path, routing, asset/SRC,
  budget/retirement and allocation-counter tests; offline partition comparison
  prints mean/peak/P99 and buffer bound at 44.1/48/96/192 kHz. Test thresholds and
  settings are fixtures, not approved product thresholds. Additional full SR,
  long-duration, all bus/route, peak scheduling, memory and DAW trials outstanding.
- Cargo.lock local package entries updated; registry dependency set unchanged.
  CI runs old DSP-only and new Hybrid-DSP checks plus both strict OpenSpec changes.
- Rust/cargo/rustfmt/clippy and OpenSpec CLI were unavailable in patch environment.
  No Rust compilation or execution is claimed. Run the CI before marking tasks.
- 6.1 remains open (approval and Phase 5 evidence). 6.2–6.5 have candidate code,
  not completed qualification. 6.6 remains open. Product policies, benchmark
  limits, full allocation/latency tests and license audit still require agreement.
  Do not mark the Change complete or archive it yet.
