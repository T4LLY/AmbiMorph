# Phase 8 candidate — live hybrid audition (v0.1.12)

The preceding request to continue Phase 8 authorizes implementation work, not
final approval of the unresolved numerical and storage policies in design §9.
No checkbox is marked complete. This is an explicit session-only audition.

- Common input gain/EQ/predelay and wet output EQ are separated from the
  algorithmic branch without changing the default FDN operation order. Existing
  Pre/Post/Parallel FX, shared Dry/Wet, output gain and bypass stay in place.
  `WetRouter` in reverb-engine accepts an already prepared zero-extra-latency
  router; FFT/IR dependencies remain outside core/engine. Existing Algorithmic
  remains the default; the optional router travels with the prepared graph.
- Outer IR-only, parallel, IR->FDN and FDN->IR are enabled for audition. IR A,
  B, sum, A->B, B->A are independent inner routes. Gains are explicit linear
  multipliers; parallel is a sum of the chosen gains, no automatic normalization.
  Direct IR sound is included in the wet response as edited, not added to the
  dry path again. Mono-to-stereo mapping reads left only; use explicit stereo
  mapping for serial stereo links. ER/Tail remains a schematic only.
- IR page finished A/B assets (including edits/generation) are shared by Arc
  with the control worker. No IR samples, file operations, mutex or preparation
  enter the callback. Preparation is transactional; failed requests retain the
  accepted graph. SRC tap-visit budget and combined FIR buffer bound per graph
  are explicit; not a whole-process memory or compute cap. The existing direct
  head candidate reports zero extra convolution samples; no new host parameter
  IDs or PDC policy introduced. Resource qualification is still required.
- Route and structural changes reuse the existing single in-flight ownership
  handoff. The old graph receives zero new input for hybrid transitions, fades
  over the existing 50 ms graph interval and is reclaimed off audio. This is
  bounded but truncates longer old tails; independent slot/FDN-state retention
  remains outstanding. IR-only skips FDN execution; its FDN is still allocated.
  Local feedback chain edits in hybrid mode use a whole-graph transaction to
  avoid stalling an unclocked FDN. Mix-only changes retain the current history.
  Convolver reset clears history/plans in place; no new allocations. Hybrid
  Freeze is explicitly rejected rather than silently promising an infinite FIR.
- Hybrid GUI displays the last accepted state and pending status; the schematic
  and candidate form are distinct from active DSP. The user explicitly applies
  a completed A/B snapshot. Reapply after further edits. All forms start unset
  except the existing Algorithmic schematic. Existing FDN presets and host
  schema are unchanged. Audition is not included in Undo/Redo, A/B comparison,
  Full presets or DAW persistence; activation/deactivation returns to FDN only.
  Loading ordinary settings during an ongoing audition edits the FDN/settings
  under that session audition; the audition can be explicitly disabled.
- Added test fixtures for all inner routes, four outer IR routes, common
  dry/gain/predelay, mono/stereo, invalid preparation, old-tail excitation,
  Freeze rejection, reset and allocation/retirement. Rust tooling unavailable
  in patch environment, so these tests have not been compiled or executed.

8.1 remains open: final limits, gain/Freeze/ER-Tail/transition policies and
qualification targets. 8.2 has the candidate described above; ER/Tail is
unimplemented. 8.3 remains open for full tail preservation, local switching,
resource qualification, overload and final Freeze/Bypass semantics. 8.4 remains
open for durable assets, state/partial presets, UI and host automation. 8.5–8.6
remain open for numerical, real-time, DAW and release verification. Earlier
Phase 6–7 gates and tasks are unchanged.

## v0.1.13 follow-up: explicit ER/Tail and retirement fade candidate

- ER/Tail is now available as an explicit session trial for A, B or parallel A+B.
  Each selected asset is resampled first and cropped at an explicit end time;
  taps before the explicit start time are zeroed without moving the time origin.
  A linear fade reaches zero at the final retained sample. This permits manual
  direct-sound exclusion. Serial A/B is rejected for this route because the
  combined response would exceed the individual early windows.
- The late FDN receives independently delayed excitation, skipping built-in ER
  and ER-to-late send. Existing spectral decay, spatial settings, dual tank and
  feedback FX remain in effect. The FDN's natural delay follows the specified
  input delay; manual timing/level/decay matching is required. No automatic
  crossover or new host latency is claimed. The delay ring is preallocated,
  included in the per-graph buffer limit and reset in place; the extra window
  work is charged to the explicit work budget. Existing routes are unchanged.
- An optional explicit retirement fade in ms is bounded by max IR frames and
  the sample counter range. On retirement the old router can extend the host's
  graph crossfade, with no new excitation to the old hybrid graph; both graph
  outputs crossfade over this interval. A blank value retains the existing host
  interval. This preserves more of the old tail but is not lossless retention;
  it can extend dual-graph CPU use and delay subsequent structural updates.
- Added reference fixtures for the IR window, late-only delayed FDN, rejection
  of invalid ranges/serial routes/budgets, reset, extended retirement, and
  allocation counting for ER/Tail. Tests require execution in the Rust/DAW
  environment. No final product policies or checkboxes have been approved.
- 8.2 now has a manual ER/Tail candidate, not certified alignment. 8.3 still
  requires independent state retention, final Freeze/Bypass and resource/overload
  policy. 8.4 still requires durable asset storage, preset/history and host
  restoration. Phase 6–7 and other gates remain open.

## v0.1.14 — integrated Phase 8 candidate

- Hybrid is now part of the same versioned `Settings` transaction as FDN,
  so graph updates, history, Undo/Redo, A/B, Full presets and host state use
  one control-side source of truth. No FFT/asset dependency enters core or
  engine. The generic offline render contract still captures algorithmic-only
  output. Existing JSON without a hybrid field restores FDN-only. A session
  audition is not serialized and is cleared on activation/deactivation.
- Explicit opt-in embeds selected decoded IRs, original samples and ordered
  edit recipes when available, mappings, routes, gains and resource settings.
  The user supplies a decoded byte limit; the preset library retains its
  existing 4 MiB JSON file limit and rejects larger saves instead of creating
  unreadable files. A Hybrid/IR partial preset replaces only that subtree.
  The editor can explicitly reload the stored snapshot for further edits.
  Content ID is recomputed on deserialize; it remains non-cryptographic.
  No implicit file references or distribution of third-party IRs. Generation
  recipe provenance, pre-deserialization host-state allocation limits, managed
  external assets/relink and final storage policy remain open.
- Optional mixed-route Freeze uses the existing FDN energy protection. The
  shared external wet input ramps down/up with Freeze; previously accumulated
  wet/IR history continues clocking. IR-only remains unsupported. In FDN->IR,
  the FIR continues filtering the held FDN; the FIR itself is never infinite.
  Existing compatible-network and feedback-chain restrictions still apply.
  Bypass retains the existing common dry crossfade and clocks wet state.
- Optional retirement hold preserves the old output at unity for a specified
  duration before the existing fade, with no new excitation to the retiring
  graph. The new graph fades in immediately, so levels and CPU may overlap.
  One old graph is still retained, then reclaimed on control side. An optional
  explicit live router buffer cap rejects replacements whose active + incoming
  router buffers exceed it. This is not an allocator/whole-process limit and
  preparation may temporarily allocate the candidate before rejection.
  Arbitrary/infinite tail preservation and independent local slot reuse remain
  open; finite holds must be sized for the response by the user.
- ER/Tail gains an explicit worker-side time/level estimate using a fresh
  impulse response, both stereo inputs where applicable, an onset threshold
  relative to the measured FDN peak and a user-supplied maximum gain. It
  aligns the measured late onset with the ER fade start and estimates gain
  from overlap energy of the unwindowed IR and shifted FDN. Estimates can be
  inspected and applied to the form before the ordinary validated graph
  transaction. This is a snapshot, not a guaranteed tonal/RT60 match or
  automatic crossfade certification. Existing manual alignment remains.
- The current convolver is a zero-added-latency candidate; installation now
  rejects a nonzero latency implementation instead of misreporting it. Host
  PDC stays zero. Nonzero-latency PDC and overload-driven adaptive quality
  remain future policies; CPU measurement and explicit budgets are retained.
- Tests cover old/session/embedded state, content-ID rejection, partial/full
  preset and history round trips, mixed Freeze, old tap preservation, live
  budget rejection and measurement/cancellation. No Rust/DAW environment in
  the patch-generation container; compilation, allocation checks, numerical
  acceptance, CPU/DAW and listening tests must still be run.

Phase 8.1 and 8.5–8.6 remain unapproved/unverified, and the above remaining
8.3–8.4 limitations are not marked complete. No approved product policy is
inferred from the opt-in candidates. Do not archive the Change until its
approval and validation gates have been satisfied.
