# Phase 10 — DSP quality candidates (v0.1.16)

## Implemented candidates

- Spectral Mist: one-sided power redistribution, DC/Nyquist weighting, separate phase and existing amplitude persistence. Power conservation applies to the frequency redistribution stage only, not the full time-varying STFT effect.
- Cloud Diffuser / Multiband Diffusion: independent deterministic delay distributions per channel. Bloom / Dark Velvet: independent tap positions and sign sequences, collision-aware normalization. Organic Modulation: staggered voice/channel phases. Granular / Reverse Cloud: separate deterministic jitter sequences and four-point cubic reads. Zero jitter remains zero; no feedback certification is added.
- Frequency Shift: `sqrt(1 + Q_bound^2)` replaces `1 + Q_bound` before the existing numerical margin. Pointwise Cauchy-Schwarz and the existing FIR L2 upper bound preserve the safety contract. Partial Mix compensation display weights applied coefficients; it is not a measured transfer magnitude or RT60.
- All 44 GUI insertion settings are shared with offline quality tools; no saved schema or GUI control ranges are changed. The improved algorithms intentionally change the sound of existing configurations that use them.

## Repeatable offline measurements

```powershell
cargo run --release --locked -p reverb-benchmarks -- --quality | Tee-Object -FilePath quality-results.tsv
```

48 kHz, 128 frames/block, reset before each response, input impulse 0.25 on both channels; FX additionally use a 0.5-second three-tone burst (220, 730, 3100 Hz; peak bound 0.25). 6 seconds for individual FX, 12 seconds for nine FDN trial configurations and 22 audition candidates. Existing non-quality benchmark invocation is unchanged. Outputs are TSV diagnostics; no audio files are written. Processing wall times are offline CPU measurements, not DAW timings. Full response is finite and truncated; in particular 60-second decays cannot be fully captured in 12 seconds. Last-100-ms energy fraction is reported as a truncation indicator. Echo density is averaged over non-silent 20-ms windows of the first second, normalized by the Gaussian reference; it is not a mixing-time threshold. Spectral flatness and observed peaks use up to eight active Hann-windowed 512-sample frames of the first second. Peaks are not FDN eigenmodes. RT60 estimates use the existing complementary-band Schroeder fit (-5 to -25 dB, R² ≥ 0.9), and are omitted for burst excitation. No new release tolerance is defined. Difference ratio is unaligned and not a perceptual audibility score. Time-varying and nonlinear responses are not LTI impulse responses.

## Unresolved / verification gates

- No Rust/OpenSpec or DAW execution in the patch environment. All CI, measurements, listening, and approval gates are open.
- Main Attack/Bloom/Tail Shape final mapping, non-exponential tails and product thresholds remain approval items in design.md; no unapproved final mapping is introduced. Existing Bloom FX and trial temporal injection remain separate.
- Legacy experimental block FX still need artifact listening and quality tuning; no preset is certified, and no modal-pole estimation, full sample-rate/load matrix, or long-time/DAW qualification is claimed. Hybrid and shared modulation approval gates are unaffected.
