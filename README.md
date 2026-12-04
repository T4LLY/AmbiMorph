# AmbiMorph

**A semi-modular reverb for designing atmospheric spaces and evolving sound textures.**

![AmbiMorph plug-in interface](docs/am.png)

AmbiMorph combines an editable algorithmic reverb with experimental convolution
processing. It is designed for ambient music, acoustic and ethnic instruments,
and sound design, with an emphasis on smooth, organic decay that preserves the
character of the original sound.

Unlike a reverb that only lets you adjust the size and decay of a fixed space,
AmbiMorph lets you shape the delay network, diffusion, frequency-dependent decay,
internal effects and impulse responses themselves. Start with a conventional
reverb or build a more unusual space from the same tools.

**Development version: 0.1.28** · Windows x64 · VST3 · MIT license

AmbiMorph is under active development. The features below are implemented, but
sound quality, performance and compatibility have not yet completed release
qualification. Experimental modes and audition presets are not certified for
production use.

## Features

- **Algorithmic reverb:** editable 4-, 8- or 16-line feedback delay networks
  (FDNs), Matrix / All-pass / Scattering diffusion, seeded and manually editable
  delay lengths, stereo width and optional dual-tank processing.
- **Frequency-dependent decay:** shape how long different frequencies linger
  with an editable RT60 curve (the target time for a 60 dB decay), rather than
  simply applying EQ to the output. Shape early reflections separately from the
  late tail.
- **Semi-modular effects:** build and reorder effect chains, then assign them
  before or after the reverb, in parallel, or to individual feedback lines
  where the effect is compatible. Texture and high-cost effects are restricted
  to the non-feedback paths.
- **Sound textures:** diffusion, bloom, organic modulation, granular and reverse
  clouds, harmonic effects, spectral processing, saturation and more. These
  tools can create evolving tails rather than just simulate a room.
- **Shared modulation:** route LFOs, random sources or an envelope follower to
  supported effect and wet-path parameters.
- **Convolution and hybrid reverb (experimental):** load WAV impulse responses
  (IRs), generate IRs, edit them non-destructively, blend two IRs and combine
  them with the algorithmic engine in several routing modes.
- **Freeze (experimental):** Static and Dynamic modes for sustaining the
  algorithmic tail, subject to configuration restrictions.
- **Presets and workflow:** audition candidates, user JSON presets, partial
  preset recall, A/B comparison, Undo/Redo and host automation for supported
  parameters. Meters, load monitoring and offline response diagnostics help
  inspect the result.

## Installation

### Requirements

- Windows x64 and a DAW or plug-in host that supports VST3.
- Stereo-to-stereo or mono-to-stereo routing; supported sample-rate range is
  44.1–192 kHz.
- The editor uses WGPU (DirectX 12 preferred on Windows, with Vulkan as an
  alternative). Actual host and graphics compatibility still needs qualification.

### Build and install from source

A qualified binary release is not established by this repository snapshot.
To try the current development version, install stable Rust with the Windows
MSVC toolchain and Visual Studio C++ build tools. Open PowerShell in the repository
root and run:

```powershell
rustup target add x86_64-pc-windows-msvc
.\scripts\build-vst3.ps1
```

The build creates the plug-in bundle at `artifacts/AmbiMorph.vst3`.
Copy the **entire** `AmbiMorph.vst3` directory to your host's VST3 scan location
(for example, `C:\Program Files\Common Files\VST3`, which may require administrator
permissions). Rescan plug-ins in the host and insert AmbiMorph on an audio track
or an effects return.

## Getting started

1. Start in **Main**, with the convolution routing set to **FDN only**.
2. Set **Mix** to balance the dry sound and reverb. On a dedicated effects return,
   a fully wet setting is a useful starting point.
3. Adjust **Size**, **Decay**, **Pre-delay** and **Width** to establish the space.
   Use the spectral decay curve to shorten low-frequency tails or let selected
   frequency ranges ring longer.
4. Explore **Presets** to audition existing sound designs, or open **Network**
   and **Effects** to build your own.
5. Save a user preset when you find a sound you want to reuse.

The shared controls are available across the editor. Mix updates while dragging;
structural changes are prepared and validated in the background, generally when
an editing gesture ends. Invalid edits leave the previous valid configuration
active. Freeze can defer structural changes until it is released.

### Editor pages

| Page | What you can do |
| --- | --- |
| Main | Shape spectral decay and early reflections, select Freeze modes, measure the wet response offline. |
| Network | Edit delay lines, diffusion, stereo distribution and optional dual-tank settings. |
| Effects | Create, reorder and assign internal effect chains and adjust texture macros. |
| Modulation | Configure shared sources and route them to supported parameters. |
| Convolution | Load, generate, edit and analyze IRs; configure live hybrid routing and audition. |
| Presets | Browse, audition, save, import and export full or partial presets. |
| Performance | Monitor processing load, transitions and diagnostics. |
| Settings | Configure editor preferences, resource limits and library locations. |

User presets are stored as JSON, by default in `%APPDATA%\AmbiMorph\Presets`.
The library location can be changed in the editor. Audition candidates are
experimental starting points, not final factory presets.

## Convolution and hybrid reverb

An impulse response describes the response of a space or filter. Convolution
uses that response to process the input, while the algorithmic FDN creates a
reverb tail using a network of feedback delays. AmbiMorph lets you combine the
recorded or synthesized character of an IR with the adjustable FDN.

### Try an impulse response

1. Open **Convolution** and select IR A or IR B.
2. Choose a WAV file using **Browse...** or enter its path and select
   **Load & audition**. The editor also supports IR generation, waveform editing
   and offline analysis.
3. Select the desired wet-path routing and check the channel mapping. Mono,
   stereo and four-channel true-stereo IRs are supported with suitable mappings.
4. With the plug-in active, leave **Auto apply IR and routing** enabled or use
   **Apply live audition** after preparing your settings.
5. Use **A/B fade** to blend the two IRs and **Conv mix** to balance the FDN and
   convolution where the chosen route permits it. Return to **FDN only** to
   remove convolution from the wet path.

| Routing | Wet signal path |
| --- | --- |
| FDN only | Algorithmic reverb only. |
| IR only | Convolution only. |
| Parallel | Algorithmic and convolution branches run alongside each other. |
| IR → FDN | Convolution feeds the algorithmic reverb. |
| FDN → IR | Algorithmic reverb feeds convolution. |
| ER / Tail | A selected early IR window is combined with a late algorithmic tail. |

A/B fade and Conv mix use constant-power blending in applicable routes; serial
routes disable controls that do not apply. ER / Tail also exposes the early IR
window, fade, late-tail delay and branch gains. Not all inner and outer route
combinations are supported. IR editing and offline previews do not themselves
replace the live graph until an audition is applied.

For advanced use, the page exposes FFT partitions, sample-rate conversion,
resource limits, ER/Tail alignment and graph retirement controls. Some options
are experimental and route-dependent. To retain IR assets in a DAW session or
preset, explicitly enable **Embed IR samples and edit recipe in DAW / presets**
where supported. Session-only auditions are not persisted.

## Development

AmbiMorph is written in Rust. The workspace separates DSP, effects, convolution,
IR processing, presets, the egui/WGPU editor and the VST3 host integration using
nice-plug.

Install Node.js and the OpenSpec CLI in addition to the build prerequisites to
run the development checks:

```powershell
npm install -g @fission-ai/openspec
.\scripts\check.ps1
```

The check script runs formatting, Clippy, workspace builds, tests, DSP tests
and all five OpenSpec validations, reporting every result even if an earlier
check fails. The repository includes `Cargo.lock`; subsequent checks and builds
use locked dependencies. If working from an initial checkout without a lockfile,
use `.\scripts\check.ps1 -BootstrapLock` to generate
one, then review and commit it.

Additional commands:

```powershell
.\scripts\dependency-inventory.ps1
cargo run --locked --release -p reverb-benchmarks
cargo run --locked --release -p reverb-convolution --example partition_bench
.\scripts\qualify-release.ps1 -PackageCandidate
```

The qualification script produces local evidence and an optional candidate
archive, not an approved release. See the [release checklist](docs/release-checklist.md)
for the offline matrix, endurance and quality measurements, VST3 validator,
manual DAW/listening tests, licensing and release gates.

### Specifications

- [Algorithmic reverb and DSP](openspec/changes/add-modular-reverb/)
- [Convolution and hybrid routing](openspec/changes/add-hybrid-convolution/)
- [Product editor](openspec/changes/redesign-product-editor/)
- [Texture processing](openspec/changes/enhance-reverb-texture-processing/)
- [GUI renderer isolation](openspec/changes/isolate-gui-renderer/)

The OpenSpec documents retain implementation history, detailed requirements and
outstanding approval and validation gates.

## License

The AmbiMorph source code is licensed under the [MIT License](LICENSE).
Third-party dependencies and imported IR assets may have separate license terms.
Binary redistribution remains subject to dependency-license and release review.
