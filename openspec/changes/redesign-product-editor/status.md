# Product editor redesign — implementation status (v0.1.6 tree, 2026-11-26)

This is an implementation status report, not a change to requirements.
Tasks of `add-modular-reverb` and `add-hybrid-convolution` are **not** marked
complete by this work.

## Implemented

- `reverb-gui` split into editor / theme / widgets / pages / controllers
  (all files < 600 lines). `wav_picker.rs` moved to
  `controllers/file_dialog.rs` with its tests; JSON open/save dialogs added.
- Common layout: header (name, version, preset menu, A/B, Undo, Redo, host
  Bypass), six macro knobs (Mix, Pre-delay, Decay, Size, Width, host Output),
  nine tabs, status bar (sync state, FDN / engine / lines, Freeze, CPU, sample
  rate, bus, reported latency, messages). Error/notice banners use ✖ / ⚠ text
  markers. Provisional dark palette.
- Apply button removed. Mix-only edits commit every frame (scalar range check);
  other edits commit after the gesture ends + 150 ms, validated by a GUI-side
  worker thread with generations. Failed validation keeps the draft and host
  configuration. External host changes win and are reported. One history entry
  per gesture; Ctrl+Z / Ctrl+Shift+Z / Ctrl+Y.
- Host Output Gain / Bypass operated through `ParamSetter` begin/set/end
  gestures (GuiContext kept from `NiceEguiApp::build`). Telemetry exposes the
  host max block size and bus for validation and display.
- Editor resizable (default 1100×780, minimum 860×600 logical); GUI scale in
  Settings, stored in `%APPDATA%\AmbiMorph\editor.json`.
- Main: direct Spectral Decay editing (drag, wheel Q, double-click add,
  right-click menu) linked to numeric fields; early reflections, late send,
  wet input, Freeze state.
- Network: line bars (ms, samples, Auto/Man/Lock, FX), inspector, Ctrl+click
  multi-selection with bulk Lock/Auto/FX, L/R fields and XY pads, explicit new
  seed and Regenerate unlocked.
- Effects: chain tabs, duplicate/delete with assignment remapping, module
  cards with drag-and-drop ordering, ON/OFF, searchable categorised Add Effect,
  type-specific panels (knobs / integer fields / tap tables), duplicate module,
  line × chain assignment table. High-cost FX remain disabled.
- IR tab (moved from Settings): IR A / IR B / Morph result views, WAV picker,
  path entry and window file drop, ordered recipe steps (Trim, Reverse,
  Stretch, Fade, Gain, Band gain, Spectral decay) with reorder/remove,
  waveform zoom/scroll, Trim/Fade handles, auto re-render (300 ms), progress
  and cancel, procedural / room / independent FDN render generation, band
  decay analysis with "unmeasurable", offline Morph with delay/gain/polarity,
  Advanced recipe JSON. Always labelled PREVIEW ONLY.
- Hybrid: six route schematics, status table, disabled controls; active route
  shown as Algorithmic / FDN only, PDC 0 samples.
- Presets: folder library using the unchanged Preset JSON schema, categories,
  search, favourites, save with overwrite confirmation, import/export/delete,
  audition with Keep/Revert, target preview before partial apply, audition
  candidates labelled as candidates, Advanced JSON text. `Preset::scope()` and
  `History::{can_undo, can_redo, has_b}` added to `reverb-presets`.
- Modulation (disabled matrix, explanation), Performance (table, fault,
  editor-sampled load history), Settings (scale, host info, quality policy,
  IR limits, preset folder, developer details).

## Verification performed

`cargo fmt --all; .\scripts\check.ps1` on Windows x64 (Rust 1.97.1, OpenSpec
CLI 1.9.0): fmt 0, clippy 0, build 0, test 0, DSP-only 0, Hybrid-DSP 0,
OpenSpec-Hybrid 0, OpenSpec 0, OpenSpec-Editor 0. `reverb-gui` has 34 unit
tests including headless rendering of all nine pages at 1100×780 and 860×600
and an end-to-end structural edit → validation → commit → undo test.
`scripts/build-vst3.ps1` produced `artifacts/AmbiMorph.vst3`.

## Not verified / outstanding

- DAW checks (task 5.3): GUI open/close, host resize and high DPI, Output Gain
  / Bypass automation gestures and conflicts, editing while a graph is queued,
  Freeze interaction, preset/IR workflows, file drop forwarding by the host,
  visual appearance. Not performed in this environment.
- Width and Wet input gain use the structural path (graph transition at the
  end of the gesture) until DSP provides continuous update paths.
- IR edits remain an editor-local preview: no live slot, persistence, IR/Hybrid
  preset scope or asset storage. Resource limits remain explicit inputs.
- Shared modulation routing, input/output meters, total graph memory, module
  profiling and transition-state display await their data paths.
- Editor insertion values (FX, IR steps, generators) and editing ranges are
  provisional, not approved sound-design defaults.

## Phase 12 candidate (0.1.19)

The historical statements above describe the original editor redesign, not
current feature availability. Phase 12 adds live peak meters, control-tick
modulation observations, actual graph/line transition state, an isolated
wet-response RT60/energy diagnostic, an isolated per-slot stereo benchmark,
and explicit IR A/B partial preset capture/apply/restore. The last-good
configuration is checked before displaying modulation values. Existing IR
embedding and resource validation remain mandatory; older preset payloads
remain readable. New IR payloads require this version or later. Diagnostics
run on independent instances and do not change the active graph. The test
response length and benchmark signal are diagnostic choices, not release
quality thresholds. Factory audition values are unchanged pending listening
and measurement; no new release approval is implied. Live per-module timing,
DAW validation and final sound-quality approval remain outstanding. Rust and
OpenSpec execution are pending on the target environment.
