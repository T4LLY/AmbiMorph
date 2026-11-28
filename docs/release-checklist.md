# AmbiMorph — Phase 13 release qualification

This is a candidate qualification procedure, not a release approval. Keep every
unverified result as NOT RUN or OPEN. Do not archive OpenSpec changes, publish
binaries, or create a release tag merely because automated checks passed.

## Automated evidence (Windows x64)

From a reviewed source revision, run:

```powershell
cargo fmt --all; .\scripts\check.ps1
.\scripts\qualify-release.ps1 -PackageCandidate
```

The second command runs all checks again, the full FDN matrix, repeated response
measurements, endurance fixtures, dependency inventory and the VST3 build. It
keeps individual logs, command exit codes, environment, revision/dirty state
and SHA-256 evidence under `artifacts/qualification/<run>/`. An optional
`-ValidatorPath` accepts a locally installed Steinberg VST3 validator executable
and passes the generated bundle as its argument. Without it, validator status
is NOT RUN. A local candidate ZIP is created only on request and if all executed
commands succeeded. This ZIP is not a redistributable license bundle.

Independent offline commands:

```powershell
cargo run --release --locked -p reverb-benchmarks -- --matrix --seconds=1
cargo run --release --locked -p reverb-benchmarks -- --endurance --seconds=60
cargo run --release --locked -p reverb-benchmarks -- --quality --quality-repeat=3 --quality-seconds=30 --quality-preset-burst
```

- Matrix: 864 cases (44.1/48/96/192 kHz × 32/64/128/256/512/1024 frames ×
  mono-to-stereo/stereo × 4/8/16 lines × Matrix/AllPass/Scattering × forced
  scalar/auto selection). One-tenth second warm-up then reset; deterministic
  asymmetric repeated bursts. Selected SIMD kernel is not proof of actual
  vector execution for every topology. This is a frame-based DSP test with
  block timing, not a VST3 callback test. Memory is the existing FX/router
  counter, not complete process or FDN memory. Structural failure exits 1;
  overloads, energy, peak and timing are evidence, not approved limits.
- Endurance: all 22 audition candidates, experimental Static/Dynamic Freeze,
  and repeated 16/8-line graph swaps. Default 60 seconds per case; use
  `-EnduranceSeconds 3600` for extended trials. Freeze/transition diagnostics
  are in stderr. Transition timing includes finite/peak checking but excludes
  graph preparation/reclamation. Not a wall-clock real-time soak.
- Hybrid regression: supported inner/outer route pairs across the four sample
  rates and both buses, including source-rate conversion, reset and rejection
  of unsupported ER/Tail serial combinations. Existing allocation and
  retirement tests remain part of CI. This is not a full hybrid CPU matrix.
- Quality: review energy, RT60, density, correlation, mono ratio, spectral
  data, overloads, response truncation and repeatability. Do not equate
  finite output with acceptable sound. Use longer renders for long decay.

## Manual evidence — all initially NOT RUN

Record exact binary SHA-256, host/version, Windows version, CPU, interface,
sample rate, block size, project, stimulus/level, elapsed time, observed result,
log or recording location, and tester. Use PASS/FAIL/NOT RUN per case and
record actual values; no assumed thresholds or product sound approval.

| Gate | Required cases / evidence | Result |
|---|---|---|
| VST3 validator | Scan, class/metadata, buses, processing, state | NOT RUN |
| DAW compatibility | Actual intended hosts, scan/load, mono and stereo, 4 rates and supported block sizes | NOT RUN |
| Automation | Mix, output, bypass, modulation master, repeated automation, project reopen | NOT RUN |
| GUI | All nine tabs, open/close, resize, high DPI, rapid edits, invalid edits, history/A/B | NOT RUN |
| IR/hybrid | All supported routes, both slots, embedded and session-only state, missing assets, ER/Tail alignment, Freeze, project reopen | NOT RUN |
| Latency/tail | Host-reported latency vs measured dry/wet paths, bypass, tail reporting, stop/restart | NOT RUN |
| Presets | Legacy v1 gain-only, v2 graph, partial scopes, embedded IR, malformed input, session restore | NOT RUN |
| Long run | Actual DAW playback, sustained/quiet input, Freeze, rapid changes, maximum intended FX/IR graphs, memory and overload trends | NOT RUN |
| Listening | Level-matched wet comparisons with percussion, sustained and ambient sources, all 22 trial presets; document revisions | NOT RUN |
| Licenses | Resolved target-specific dependency terms, transitive notices, selected features, binary redistribution, rights to IR assets | NOT RUN |
| Metadata | Vendor, contact, distribution name and final version confirmed | NOT RUN |
| Spec approval | Approved numerical limits, unresolved questions, full task evidence, change archive authorization | OPEN |

## Release gate

Review `dependency-licenses.csv` and the resolved source license texts, include
all applicable notices in the final distribution, and review any non-MIT
obligations. No automatic determination of license compliance is made by this
script. The project MIT LICENSE covers the project, not every dependency or IR.
Record accepted target hosts, numerical budgets and acoustic acceptance with
the owner. Keep the existing OpenSpec task checkboxes open wherever evidence or
approval is missing. Only after actual approval, build from the approved clean
revision, repeat evidence collection, and create the approved version tag and
archive the completed OpenSpec changes. Do not distribute the local candidate.
