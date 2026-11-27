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
