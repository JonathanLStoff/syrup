# SYRUP Architecture

**SYRUP** (*Signal Yielding Rust Universal Plugin*) is a modular, real-time-safe Rust framework for building cross-platform audio plugins, plugin hosts, and audio applications from a single codebase targeting Windows, macOS, Linux, iOS, and Android.

## Architectural Pillars

1. **First-Party Engine Foundations (`atome` & `vtome`)**
   - **`atome`** supplies the low-level real-time audio engine: generic sample types (`i8`..`f64`), lock-free sample-accurate output scheduling, capture streams, multi-device routing, core audio codec decoding/encoding, built-in DSP effects, and plugin-hosting primitives. Shared device backends (ALSA, JACK, Oboe, DirectSound, OpenSL ES, duplex, clock drift compensation), codec extensions, and host formats live upstream in `atome` and are wrapped by `syrup-*`.
   - **`vtome`** supplies the video foundation for `syrup-video`: pure-Rust MP4/Matroska demuxing, OS-native H.264 decode/encode, AV1 encoding, `wgpu` surface rendering, and `atome`-clock synchronization, extended by SYRUP with camera capture.
2. **Strict Headless vs. UI Separation**
   - Audio processing, DSP, MIDI, codecs, device I/O, and headless plugin hosting (`syrup-audio-processors-headless`) carry **zero** GUI, windowing, or WebView dependencies.
   - Editors, parameter UI attachments, native widgets, Tauri/`wry` hybrid WebViews, and video views layer cleanly above the headless core.
3. **Real-Time Safety & `unsafe` Isolation**
   - High-level crates enforce `#![forbid(unsafe_code)]`.
   - Every `unsafe` block lives inside dedicated FFI, SIMD, or lock-free RT-backend crates with an explicit `// SAFETY:` invariant.
   - Audio callbacks never allocate, lock mutexes, or block on I/O. Denormals are suppressed via `ScopedNoDenormals` and `snapToZero`.
4. **Unified Hybrid UI (Tauri v2 + `wry` + `@syrup/ui`) & Native Rust GUI**
   - **Standalone apps (Desktop + iOS + Android):** Run inside a full **Tauri v2** shell.
   - **DAW Plugin Binaries (VST3, CLAP, AU, AUv3, LV2, AAX):** Embed Tauri's **`wry`** WebView as a child view (`WebViewBuilder::new_as_child`) directly inside the host-supplied native window handle (`HWND`, `NSView`, `UIView`, X11/GTK), avoiding event-loop ownership conflicts with the DAW.
   - **Shared Bridge & `@syrup/ui`:** Both Standalone and plugin editors expose the exact same Rust↔JS IPC bridge, `syrup://` binary asset protocol, and typed parameter attachments, paired with framework-agnostic plug-and-play audio Web Components (`<syrup-knob>`, `<syrup-slider>`, `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>`, `<syrup-adsr>`, `<syrup-xy-pad>`, `<syrup-keyboard>`, `<syrup-preset-bar>`, `<syrup-toggle>`, `<syrup-select>`).
   - **Native Rust GUI:** Full retained widget tree (`syrup-gui-basics`) backed by `wgpu`, SIMD-vectorized software rendering, OpenGL / OpenGL ES (`syrup-opengl`), and optional Direct2D / CoreGraphics paths for zero-WebView plugins.

## Layered Dependency Graph

```text
+-----------------------------------------------------------------------------+
|  User Plugins, Hosts, and Standalone Apps (Desktop + iOS + Android)         |
|  Packaged via `syrup-cli` (`cargo syrup`) + `syrup-build`                   |
+--------------------------------------+--------------------------------------+
                                       |
          +----------------------------+----------------------------+
          v                                                         v
+-----------------------------------+     +-----------------------------------+
|  UI & Hybrid WebView Layer        |     |  Plugin Format Export Layer       |
|  - syrup-gui-extra (Tauri / wry)  |     |  - syrup-audio-plugin-client      |
|  - @syrup/ui (Web Components)     |     |    CLAP, VST3, AU, AUv3, LV2,     |
|  - syrup-gui-basics, animation    |     |    Standalone, AAX, ARA, VST2,    |
|  - syrup-graphics, syrup-opengl   |     |    Unity (multi-processor binary) |
|  - syrup-audio-processors (UI)    |     +-----------------------------------+
|  - syrup-audio-utils (widgets)    |                       |
|  - syrup-video (vtome + camera)   |                       |
+-----------------+-----------------+                       |
                  |                                         |
                  +--------------------+--------------------+
                                       v
+-----------------------------------------------------------------------------+
|  Headless Real-Time Core (ZERO GUI dependencies)                            |
|  - syrup-audio-processors-headless (AudioProcessor, Graph, Hosting)         |
|  - syrup-dsp (ProcessSpec/Context, SIMD, FFT/FFTW/MKL, Convolution, Filters)|
|  - syrup-audio-basics, syrup-audio-devices, syrup-audio-formats             |
|  - syrup-midi-ci (MIDI 1.0, MPE, UMP/MIDI 2.0, MIDI-CI), syrup-osc          |
|  - syrup-core, syrup-events, syrup-data-structures (ValueTree, Undo/Redo)   |
+--------------------------------------+--------------------------------------+
                                       |
                                       v
+-----------------------------------------------------------------------------+
|  First-Party Foundations & OS/ABI Boundaries                                |
|  - atome (cpal I/O, mixer, Symphonia/OS codecs, FLAC, VST3/AU/AUv3 host)    |
|  - vtome (OS H.264, AV1, wgpu video, atome clock sync)                      |
|  - OS Audio/MIDI/Graphics/WebView APIs & Opt-In External Plugin SDKs        |
+-----------------------------------------------------------------------------+
```

## Codec & Third-Party SDK Policy

- **Patent-pooled codecs (AAC, H.264):** Decoded/encoded strictly via OS-provided frameworks (AudioToolbox/VideoToolbox, Media Foundation, MediaCodec, GStreamer). Never bundled.
- **Proprietary or copyleft SDKs (ASIO, VST2, AAX, ARA, FFTW, Intel MKL):** Strictly opt-in behind Cargo feature flags and explicit external SDK paths.

## Related Documents

- [Modules Reference](./modules.md)
- [Parameters, Automation and Notes](./parameters-and-notes.md)
- [Web Controls](./web-controls.md)
- [Audio Thread Checks](./audio-thread-checks.md)
- [Platform Targets & Backends](./platforms.md)
- [Plugin Format Matrix](./plugin-formats.md)
- [Linux Build Dependencies](./linux-dependencies.md)
- [Architecture Decision Records](./adr/README.md)
