# Phase 7 — candidate offline IR processing (v0.1.5)

Phase 6 CI passed according to the user; the exact post-format/post-test tree
was not uploaded. This patch is based on the last ZIP plus the Phase 6 patch.
The existing OpenSpec approval gates and all tasks remain in force. This is
not a claim that Phase 7 or the hybrid Change is fully verified.

## Implemented candidate interfaces

- `reverb-ir::offline`: ordered, non-destructive edit recipes bound to the
  decoded original content ID and algorithm version; waveform min/max bins;
  trim, reverse, gain, linear fades and varispeed windowed-sinc stretch.
  Stretch changes pitch; pitch-preserving stretch has not been chosen.
- Complementary first-order filter bank (overlapping bands, causal, not a
  brick-wall bank), static per-band amplitude gains, Schroeder energy decay
  estimates with explicit regression interval, minimum points and R², and
  bounded exponential correction of measured decay. Unmeasurable bands are
  errors for edits. No noise-floor estimation or exact RT60 guarantee; do not
  treat a fit from a truncated or noisy response as ground truth. Re-measure
  the edited IR. The max_gain is caller-provided (1 = attenuation only).
- Linear IR morph with explicit per-source nonnegative time padding, signed
  gain/polarity and amount. Requires equal rate, channel count and caller-
  verified channel meaning. Endpoints are aligned, padded and gain-adjusted
  originals. No automatic phase matching or continuous live morph yet.
- Seeded procedural noise plus explicit fractional early taps, band decay,
  late start and attack envelope. No automatic normalization.
- Rectangular image-source room: explicit sound speed, dimensions, positions,
  six walls with per-band energy absorption, total reflection order, direct
  inclusion and reference distance. Pressure scales as 1/r; reflection
  amplitude is sqrt(1-absorption). Linear fractional taps; band coloration
  by the complementary bank; finite response is truncated at requested
  frames. Receiver-major then source-minor, LL/LR/RL/RR for two by two.
  No diffraction, air loss, directional radiation or complex room geometry.
- `reverb-hybrid::render`: prepare a fresh algorithmic graph from Settings
  (including its seeds and FX), capture 100% wet with unity output gain and
  no Freeze, separate left/right excitations for stereo. Returns raw stimulus
  response and recipe (do not silently divide by stimulus). Nonlinear/time-
  varying snapshots are not equivalent LTI transfer functions.
- Offline `Job` provides frame and cumulative work-unit limits plus atomic
  progress and cooperative cancellation. Units are operation estimates, not
  elapsed-time percent or exact memory bytes. Caller selects limits; file
  decode and existing FDN preparation cannot be interrupted within a single
  call. No new work occurs in the audio callback. Product-wide total memory,
  generation cost ceilings and cancellation latency are not certified.
- Provisional preview in Settings, preserving the existing seven tabs. Worker
  thread loads WAV, edits the original, generates candidate noise/room IRs,
  and morphs the previous processed IR with a second WAV. Waveform is visually
  scaled only. Failed/cancelled jobs retain the previous preview; successful
  Load/Generate/Morph creates a new preview original. Edit always starts from
  the current original. Preview is editor-local, not persisted, not an IR
  slot, and does not change audio. GUI placement is provisional pending Phase 8.

## Preview usage (not product defaults)

Enter explicit max frames, max work units and file byte limit when loading.
For example, for a small test use 100000 frames, 20000000 work units and
4000000 file bytes, then choose Load WAV and enter an absolute local path.
Choose Edit and create an empty recipe to obtain the actual original_id. The
`edits` array uses serde's externally tagged enum. Examples of elements:

```json
[ {"Trim":{"start":0,"end":4800}}, "Reverse",
  {"Stretch":{"ratio":2.0,"sinc_radius":16}},
  {"Envelope":{"fade_in":0,"fade_out":100}}, {"GainDb":-3.0},
  {"BandGain":{"edges_hz":[1000.0],"gains":[1.0,0.5]}} ]
```

All values are test inputs, not approved ranges/defaults. `SpectralDecay` takes
`edges_hz`, `bands` (objects containing `target_seconds`, `max_gain`), and
`analysis` (`upper_db`, `lower_db`, `min_points`, `min_r_squared`). For Morph,
select a second compatible WAV and provide e.g.:

```json
{"alignment":{"delay_a":0,"delay_b":0,"gain_a":1.0,"gain_b":1.0},"amount":0.5}
```

Procedural example:

```json
{"rate":48000,"frames":48000,"seed":42,"band_edges_hz":[1000.0],"bands":[{"rt60_seconds":1.0,"gain":0.1},{"rt60_seconds":0.5,"gain":0.1}],"reflections":[[{"delay_samples":12.5,"gain":0.4}]],"late_start":100,"attack_frames":200}
```

Room example (six walls, one band; these are arbitrary test coordinates):

```json
{"rate":48000,"frames":48000,"dimensions_m":[6.0,5.0,3.0],"sources_m":[[1.0,1.0,1.0]],"receivers":[{"position_m":[2.0,2.0,1.0]}],"speed_m_s":343.0,"band_edges_hz":[],"walls":[{"absorption":[0.3]},{"absorption":[0.3]},{"absorption":[0.3]},{"absorption":[0.3]},{"absorption":[0.3]},{"absorption":[0.3]}],"max_order":2,"include_direct":false,"reference_distance_m":1.0}
```

## Remaining gates / validation

7.1: approval of product edit ordering/ranges/defaults, stretch and morph
policy, filter/decay bank quality, room model and limits, asset persistence.
7.2–7.4: candidate implementations only; noise-floor-aware RT60, perceptual
validation, pitch-preserving stretch if chosen, time-varying IR-side filtering
and modulation, continuous morph and high-quality room propagation remain.
7.5: preview only; visual editing controls, measured decay plots, live slot
application, algorithmic-render UI, IR partial preset/history/asset storage
and host-state restoration remain. No automatic remapping of source channels.
7.6: tests added; actual Rust fmt/clippy/build/test, long IR quality and all
sample rates, performance/memory and OpenSpec strict must be run. Existing
FDN-only/Hybrid-DSP checks remain. No task is checked off solely by this patch.

No new external packages: existing serde/serde_json are reused, and dependency
edges are one-way. The original DSP core and plugin processing are unchanged.
