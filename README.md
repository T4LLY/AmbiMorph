# AmbiMorph

Lightweight semi-modular algorithmic reverb. Current development version: 0.1.6.

Phase 4 connects the seven-page editor to the prepared DSP, including editable
network, decay, spatial and lightweight feedback-chain settings. Use Apply to
validate and submit a draft. The control worker prepares changes and returns
retired state off the audio callback. JSON graph presets, partial loads and
history are available; audition presets remain candidates. Output gain and
bypass are host-owned parameters. See `phase-4-status.md` for outstanding
product and validation gates; this is not a finished release.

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

The new IR/convolution/hybrid crates are not connected to VST3 yet. The existing
algorithmic plugin continues to use the original DSP. See
`openspec/changes/add-hybrid-convolution/phase-6-status.md` for pending approvals.

```powershell
cargo fmt --all; .\scripts\check.ps1
cargo run --locked --release -p reverb-convolution --example partition_bench
```

Phase 7 adds experimental offline IR processing and a Settings preview.
See `openspec/changes/add-hybrid-convolution/phase-7-status.md` for explicit
limits, JSON examples and outstanding work. Preview does not affect DAW audio.
