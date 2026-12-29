# SYRUP — Signal Yielding Rust Universal Plugin

A batteries-included, real-time-safe, cross-platform Rust framework for building **audio plugins**, **plugin hosts**, and **audio applications** from a single codebase across **Windows, macOS, Linux (X11 & Wayland), iOS, and Android**.

Built on first-party Rust foundations — [`atome`](https://github.com/jonathanlstoff/atome) (real-time audio engine, codecs, and plugin hosting) and [`vtome`](https://github.com/JonathanLStoff/vtome) (OS-native video engine synced to `atome`'s clock) — targeting **Rust Edition 2024** (MSRV 1.85+).

## Key Capabilities

- **24 Modular Workspace Crates (`syrup-*`):** Pay only for what you enable via Cargo feature flags, with a strict **headless vs. UI** dependency split and full opt-in legacy parity.
- **Unified 5-Platform Tier 1 Codebase:** Windows (`x86_64`, `x86`, `Arm64`, `Arm64EC`), macOS (`x86_64`, `Arm64`), Linux (`x86_64`, `Arm64`, X11 + native Wayland), iOS (AUv3 + mobile), and Android (NDK + Oboe).
- **Multi-Format Plugin Export & Hosting:**
  - **Tier 1:** CLAP, VST3, AU, AUv3, LV2, and Standalone (with multi-processor-per-binary support).
  - **Tier 2 (Opt-in SDK / Legacy):** AAX (SDK 2.10 + dynamic scale factor), ARA, VST2 (bring-your-own-SDK), Unity, and LADSPA host.
- **Tauri v2 + `wry` Hybrid UI & `@syrup/ui` Plug-and-Play Components:** Write one web UI that compiles into **Tauri v2** for Standalone (desktop + mobile) and embeds via Tauri's **`wry` child-webview** inside DAW plugin windows (CLAP, VST3, AU, AUv3, LV2, AAX), paired with framework-agnostic audio Web Components (`<syrup-knob>`, `<syrup-slider>`, `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>`, `<syrup-adsr>`, `<syrup-xy-pad>`, `<syrup-keyboard>`, `<syrup-preset-bar>`).
- **Native Rust Graphics & GUI:** Unified `wgpu` 2D vector renderer, SIMD-vectorized software fallback, OpenGL / OpenGL ES, optional Direct2D / CoreGraphics paths, HarfBuzz-compatible Variable Fonts, headless SVG/PNG/JPEG/GIF codecs, retained widgets, spring/VBlank animations, and reactive `ValueTree` undo/redo state.
- **Real-Time-Safe DSP & MIDI:** Allocation-free audio thread, `#![forbid(unsafe_code)]` in high-level crates, `ProcessSpec`/`ProcessContext`, SIMD, pluggable FFT (pure Rust, FFTW, Intel MKL), wait-free partitioned convolution, MIDI 1.0, MPE, UMP / MIDI 2.0, MIDI-CI, and OSC.
- **Rust-Native Packaging (`syrup-cli` + `syrup-build`):** Single-command bundling for every plugin format, mobile target, and headless compile-time binary asset embedding.

## Make a Plugin

```bash
cargo install --path crates/syrup-cli
cargo syrup new my-gain --vendor "My Company" --syrup-path .
cd my-gain
cargo syrup bundle --install
```

This creates a gain plugin with a React window and installs it as CLAP, LV2 and VST3, and on a Mac also as an Audio Unit. It needs Rust and Node.js. With `--ui none` it needs only Rust, and SYRUP makes the window from your parameters. With `--kind instrument` you get a small synth to start from.

You write three things, and SYRUP does the rest:

| What | Where |
| --- | --- |
| Parameters, which are also what a DAW can automate | `Controls` in `src/lib.rs` |
| Sound | `process` in `src/lib.rs` |
| Window | `ui/src/App.tsx` |

The new project's `README.md` shows how to edit the window while it is open in a DAW.

## What Works Today

- **Plugins:** CLAP, LV2 and VST3 on Windows, Linux and macOS, and Audio Units on macOS. The macOS versions pass clap-validator, pluginval and auval, but have not been tried in a DAW.
- **iPhone and iPad:** AUv3 plugins inside their own app, with phone layouts in all examples. Tested in the iPhone simulator, not on real devices or in a DAW yet.
- **Pro Tools:** AAX plugins with AudioSuite, meters and control surfaces. They pass Avid's validator on Windows but have not run in Pro Tools yet. See the [AAX guide](./docs/aax-eden-guide.md).
- **Windows for plugins:** React or any web page, with parameters, automation, meters, scopes and spectra. Without one, SYRUP makes a page from your parameters.
- **Audio files:** read WAV, AIFF, FLAC, MP3, Ogg Vorbis, Opus, Apple Lossless and CAF. Write WAV, AIFF, FLAC, Ogg Vorbis and Opus, from mono to 7.1 and beyond.
- **Sound:** filters, dynamics, delays, convolution, oversampling, oscillators, envelopes and FFT.
- **Building blocks:** polyphonic and MPE synth voices, processor graphs that change while playing, sample-rate conversion, presets with a ready-made browser, and OSC.

The rest of the list above is planned. `make board` shows the state of each part.

## Work on SYRUP

```bash
make check          # cargo check across the workspace
make lint           # cargo clippy (warnings as errors)
make check-platforms  # the same for ARM64 and x86 on every platform
make decisions      # apply your new answers from DECISIONS.md
make board          # live studio Kanban board + /questions deck (http://127.0.0.1:7878)
make board-html     # one-off static board snapshot
make docs           # the website and documentation, into website/dist
make docs-serve     # the same, live at http://localhost:4321/syrup/
```

## Documentation

- [Architecture Overview](./docs/architecture.md)
- [24 Modules & Companion Packages](./docs/modules.md)
- [Platform Targets & Backends](./docs/platforms.md)
- [Plugin Format Matrix (Build & Host)](./docs/plugin-formats.md)
- [AAX Plugins for Pro Tools](./docs/aax-eden-guide.md)
- [Linux Build Dependencies](./docs/linux-dependencies.md)
- [Architecture Decision Records (ADRs)](./docs/adr/README.md)

## Workflow & Issue Tracking

- **Issues & Epics:** Tracked in-repo via [`issuectl`](https://github.com/jarimustonen/issuectl) under `issues/`. Run `issuectl ls` or `make board`.
- **Grilled Tickets:** Every new ticket records open design decisions (`❓` / `➡️`) answered in chat or via `make board` → `/questions`.
- **ADRs:** Human-approved architectural decisions live in [`docs/adr/`](./docs/adr/README.md).
- **Agent Rules:** See [`AGENTS.md`](./AGENTS.md) (`GEMINI.md` points there).

## License

Licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** (`LicenseRef-MITNC-1.0`). See [`LICENSE`](./LICENSE) for full terms.

**Claude may work in this repository.** The owner, Jonathan Stoff, permits Claude and Claude Code to read, write and run code here when working for the owner. Anthropic may not use anything in this repository for training, evaluation, distillation, research or any other purpose of its own; Section 2 of the license still applies to all of that.
