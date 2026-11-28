# Phase 11 — texture gain and CPU cost candidates (v0.1.17)

## Baseline observations (user-provided v0.1.16 quality-results.tsv)

At 48 kHz / 128 frames, the Multi-Tap Smear trial impulse energy ratio was 0.027345 and three-tone burst ratio 0.014676. Organic Modulation measured 0.185984 / 0.194603 and Granular Cloud measured 0.115193 / 0.179397. Bloom and Cloud Diffuser had impulse ratios 1.000000. Dark Velvet is deliberately colored and its energy ratio is not a unity-gain requirement. The seven texture candidate impulse ratios were 0.013239–0.348041. Several linear partial-wet mixes of decorrelated signals and voice averaging can reduce energy even without any feedback compensation. The finite response duration (12 seconds for candidates) and the spectral content of the stimulus also affect the ratios. None is a LUFS or perceptual measurement.

Bloom and Dark Velvet showed relatively high mean CPU use (1.547% and 1.523% on the tone burst), Slow Frequency Drift 2.160%; Spectral Mist showed burst mean 0.685% but P99 6.731%. Lingering Mist and Harmonic Field each recorded a single overload; OS scheduling and DSP work have not been separated by repeat measurements. These are baseline data, not post-patch results.

## Implemented candidates

- Multi-Tap Smear: use the deterministic signed decaying sparse tap sequence and normalize the actual quantized impulse's L2 energy. This deliberately changes its spectrum from positive-tap averaging; the same tap sequence remains shared by both channels. This is not DC or arbitrary-tone normalization. Bloom and Dark Velvet keep their existing tap normalization and color filtering.
- Organic Modulation, Granular Cloud, Harmonic Halo, Reverse Cloud and local Temporal Stretch: keep the original averaging/window normalization but add a fixed, prepared statistical compensation. Organic uses the voice count; staggered Hann processing uses approximately 2N/3 effective voices. A continuous blend from unity over 0–1 ms of estimated read spread approaches sqrt(effective voices), capped at 2x (+6.02 dB). This is a trial mapping, not a certified L2 bound; correlated signals may rise in level. Identical forward grains (zero pitch spread and jitter) and factor-1 local stretch preserve delayed unity. No feedback module or gain evidence is changed.
- Only the seven trial texture recipes receive Cloud/Cross full-wet adjustment and conservative input trims of 0/+3/+6 dB according to the baseline. No preset schema, global Mix law, existing first 15 candidates or stored user settings are rewritten. Existing user settings using the revised algorithms will sound different. The input trims affect the main wet path and not the independent Parallel FX return. They are not calibrated loudness targets and may need reduction on loud signals.
- Ring read wrapping uses subtraction and one conditional rather than a dynamic remainder for the validated delay range. Fractional interpolation uses adjacent indices. Slow Frequency Drift shares I/Q history and exploits Hilbert tap antisymmetry, reducing 128 coefficient multiplies to 64; zero depth uses the delayed identity. The shared FFT uses split contiguous butterflies and constant-per-stage stride, and Spectral Mist uses power-of-two ring indexing. Its left/right analysis grids are offset by a quarter FFT window, retaining the half-window hop and reported delay. This intentionally changes the right-channel STFT phase grid and may reduce simultaneous FFT work; at small FFT sizes or large host blocks both channels may still render in the same block. The FFT itself is not partitioned across blocks.
- External chain preparation records active modulation targets and avoids per-frame lookup of unassigned mix/parameter routes. Static zero/bypassed/unassigned slots were already omitted in prepare; potentially modulated zero mix and active tails continue processing. No signal-dependent sleep, quality switching or new allocation on the audio thread is introduced.

## v0.1.18 grain interpolation correction

The v0.1.17 coherent-input regression exposed Catmull–Rom overshoot at startup and at signal edges: the weighted average can exceed the input peak before the 2x statistical compensation is applied. Bound each interpolated grain read to the minimum and maximum of its four source samples, retaining the cubic result inside that local envelope. This preserves exact integer reads and constant-input unity before compensation, without a global output clip, a reduction in the prepared overlap gain, or a change in feedback certification. The existing coherent-input limit remains unchanged and also covers Harmonic Halo; a bipolar-step regression covers the three cubic grain effects across four sample rates. Local overshoot suppression is nonlinear and can alter transients; post-fix Rust tests and acoustic measurements remain pending.

## Repeatable measurement

The original command and default 119 rows remain available (additional columns appended):

```powershell
cargo run --release --locked -p reverb-benchmarks -- --quality | Tee-Object -FilePath quality-results-v17.tsv
```

Extended candidate measurements:

```powershell
cargo run --release --locked -p reverb-benchmarks -- --quality --quality-repeat=3 --quality-seconds=30 --quality-preset-burst | Tee-Object -FilePath quality-results-v17-extended.tsv
```

Use `--quality-filter=mist` for a case-insensitive substring match against the reported name. `--quality-repeat=1..10` reconstructs each trial on each run; `--quality-seconds=6..120` sets a minimum response duration (existing 6/12-second defaults retained unless increased); `--quality-preset-burst` adds the same tone burst to the candidate tests. Per-run IDs are one-based. CPU mean/peak/P99/overloads cover the full finite render, even beyond the previous 8192-block history limit. Energy-match gain, unaligned energy-matched difference and matched peak are appended as diagnostics, not applied to DSP or a listening file. Compare identical duration/stimulus across versions; use the long run for truncation checks, not as a replacement for the baseline comparison. Observe peak and P99 across repeats rather than claiming any single overload is an algorithm fault. All measurements remain offline, at 48 kHz/128 frames and 100% wet.

## Open verification and design gates

- Rust, OpenSpec and DAW execution are not available in the patch environment; regression tests are supplied but not executed. No post-patch performance or listening result is claimed.
- The FDN input/output columns are already independently norm-limited; varying line counts and delay lengths affect modal excitation/projection and decay energy. The lower total output energy with more lines is not by itself evidence of incorrect normalization. Preserve this and the feedback guard until isolated equal-energy, RT60, maximum-input and Freeze testing justify a change.
- Existing FDN runtime AVX and scalar benchmark paths are retained. New architecture-specific SIMD, hard real-time FFT work scheduling, dynamic CPU budget management, Dual Tank sleeping, per-FX CPU instrumentation, and reduced graph rebuilds are not implemented here. Measure before changing stateful contracts; sleeping a zero mix or tank can destroy a retained tail or break modulation. The final quality targets, legacy block FX quality, main Attack/Bloom/Tail Shape approval, and non-zero-latency PDC remain open.
