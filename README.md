# AmbiMorph

Semi-modular algorithmic and experimental hybrid reverb. Current development version: 0.1.28.

Phase 4 connected the editor to the prepared DSP. The product editor redesign
(`openspec/changes/redesign-product-editor/`) replaces the Apply button: Mix is
applied while dragging, other edits are validated off the GUI thread and applied
when the gesture ends; invalid edits keep the previous configuration. The editor
has nine tabs (Main, Network, Effects, Modulation, IR, Hybrid, Presets,
Performance, Settings), a common header with presets, A/B, Undo/Redo and host
Bypass, and macro knobs including the host Output gain. The control worker
prepares changes and returns retired state off the audio callback. Presets are
JSON files in a library folder (default `%APPDATA%\AmbiMorph\Presets`); audition
presets remain candidates. IR editing is non-destructive; the Hybrid page supports
explicitly applied live auditions. See `phase-4-status.md` and the redesign
`status.md` for outstanding
product and DAW validation gates; this is not a finished release.

## Windows x64 development

Install Rust Stable (MSVC target and C++ build tools), Node.js and OpenSpec CLI.
From the repository root:

```powershell
./scripts/check.ps1 -BootstrapLock
```

The first run generates `Cargo.lock` only if it does not exist. Review and commit
that file; all subsequent CI runs use `--locked` and fail if it is absent or stale.
If formatting differs, run `cargo fmt --all` and repeat the checks. The check
script runs all checks even when an earlier command fails and reports exit codes.

```powershell
./scripts/dependency-inventory.ps1
./scripts/build-vst3.ps1
cargo run --locked --release -p reverb-benchmarks
```

The VST3 bundle is created in `artifacts/AmbiMorph.vst3`. Copy the bundle to a DAW
VST3 scan directory for the audition test. Verify stereo and mono-to-stereo signal
routing, audible reverb, gain automation, parameter state recall, GUI open/close,
and zero reported latency. Check actual Windows x64 build and DAW behavior;
this patch does not claim those tests have passed. Vendor name is provisional;
URL/email and distribution metadata require confirmation before release.

The dependency inventory is a starting point, not a completed license audit.
Review resolved license texts, feature selection, and redistributable notices
before distributing a binary. No release or tag is implied by a source patch.

References for the chosen API: https://docs.rs/nice-plug/0.4.2/nice_plug/prelude/trait.Plugin.html,
https://docs.rs/nice-plug-egui/latest/nice_plug_egui/ (0.6.0 API inspected),
and https://docs.rs/egui/0.37.0/egui/.

See `openspec/changes/add-modular-reverb/` for the product specification and the
remaining approval/validation gates.

## Phase 6: offline convolution candidate

The IR/convolution/hybrid crates originally provided the offline candidate.
The algorithmic plugin still uses the original DSP by default. See
`openspec/changes/add-hybrid-convolution/phase-6-status.md` for pending approvals.

```powershell
cargo fmt --all; .\scripts\check.ps1
cargo run --locked --release -p reverb-convolution --example partition_bench
```

Phase 7 adds experimental offline IR processing; its preview now lives in the IR tab.
See `openspec/changes/add-hybrid-convolution/phase-7-status.md` for explicit
limits, JSON examples and outstanding work. IR editing alone does not affect DAW audio.

## Phase 8: live hybrid audition

Load or generate IR A/B in the IR page and wait for editing to finish. In Hybrid,
select an outer route and A/B route and choose the explicit mappings. Two knobs
in the main knob row drive the hybrid at constant power: A/B fade (0 % = IR A
only, 100 % = IR B only, between = A + B) and Conv mix (0 % = FDN only, 100 % =
IR only, between = Parallel; in ER/Tail it balances early IR against late FDN).
Serial routes (A → B, IR → FDN, FDN → IR) dim the knob that does not apply.
Enter FFT partition sizes, SRC radius and policy, and buffer/frame/work limits.
Click Apply live audition while the plugin is active (or keep Auto apply on).
Turn Conv mix to 0 % or select the FDN only route to remove the trial. The hints
in the controls are examples, not defaults.

ER/Tail allows a manual initial IR window (start/end/fade in milliseconds)
and an intentional delay before the late FDN. A/B or parallel A+B is supported;
FDN early reflections are omitted in this mode. Use the existing Decay curve
and branch gains to match the late response. A nonzero start mutes earlier IR
taps without changing later tap times. The optional retirement fade extends
the entire graph crossfade, so longer fades delay subsequent structural edits.
Explicitly embedded IR assets can persist in DAW sessions and presets; session-only
auditions are not persisted. Experimental FDN Freeze, automatic ER/Tail alignment,
and retirement hold are available under route-specific constraints. Full independent
tail preservation, final asset policy, nonzero PDC and CPU qualification remain
subject to approval. See `openspec/changes/add-hybrid-convolution/phase-8-status.md`.

## Phase 13: release qualification

```powershell
.\scripts\qualify-release.ps1 -PackageCandidate
```

See `docs/release-checklist.md` for the offline matrix, endurance and quality
measurements, optional validator, manual DAW/listening tests and license gates.
The archive is a local candidate, not an approved distribution.
