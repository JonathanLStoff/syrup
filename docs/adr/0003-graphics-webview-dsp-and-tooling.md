# ADR-0003: Tauri v2 + `wry` Plugin-Safe Hybrid UI, Native Graphics, RT-Safe DSP, and `syrup-cli` Tooling

- **Status:** Accepted
- **Date:** 2026-12-23
- **Source:** Human-approved during initial architecture grilling session (2026-12-23)

## Context

Modern audio plugins increasingly use web technologies (HTML/CSS/JS/TypeScript) alongside native GPU-accelerated vector UIs, while developers want ergonomic, plug-and-play audio controls without rebuilding knobs, meters, or parameter bindings for every plugin.

However, standard desktop/mobile web shells such as full `tauri::App` own the OS process event loop (`tao::EventLoop::run`). That works cleanly for Standalone desktop and mobile applications, **but fails inside DAW plugin binaries** (VST3, CLAP, AU, AUv3, LV2, AAX), where the host DAW owns the main event loop, passes a raw native parent window handle (`HWND`, `NSView*`, `UIView*`, X11 window) to each plugin editor, and may host multiple plugin instances in one process.

Meanwhile, Tauri's underlying WebView crate (`wry`) supports attaching directly to a host-provided parent window handle via `WebViewBuilder::new_as_child` without taking over the event loop.

## Decision

1. **Unified Tauri v2 + `wry` Hybrid WebView Stack (`syrup-gui-extra` + `@syrup/ui`):**
   - **Standalone Applications (Windows, macOS, Linux, iOS, Android):** Run on **Tauri v2**, providing full native windowing, mobile packaging, and OS integration.
   - **Embedded Plugins (VST3, CLAP, AU, AUv3, LV2, AAX):** Embed Tauri's **`wry`** engine as a child view (`WebViewBuilder::new_as_child`) directly inside the DAW-supplied parent window handle (`HWND`, `NSView`, `UIView`, X11/GTK WebKit2), backed by OS-native engines (Edge WebView2 with optional static loader, WKWebView, WebKitGTK, Android WebView).
   - **Single IPC Bridge & Resource Protocol:** Both Standalone Tauri and embedded `wry` plugins expose the exact same SYRUP Rust↔JS IPC bridge (`evaluateJavascript`, `emitEventIfBrowserIsVisible`, event listeners, initialization data, user scripts), binary resource provider (`syrup://`), and typed parameter attachments (`WebSliderParameterAttachment`, `WebComboBoxParameterAttachment`, `WebToggleButtonParameterAttachment`). One web frontend compiles unchanged across every plugin format and standalone target.
   - **Plug-and-Play Audio Web Component Library (`@syrup/ui`):** SYRUP ships framework-agnostic Custom Elements (`<syrup-knob>`, `<syrup-slider>`, `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>`, `<syrup-adsr>`, `<syrup-xy-pad>`, `<syrup-keyboard>`, `<syrup-preset-bar>`, `<syrup-toggle>`, `<syrup-select>`) that bind declaratively to SYRUP `AudioProcessor` parameters and work in plain HTML, React, Svelte, Vue, or Solid.
2. **Native 2D Graphics, GPU/OpenGL & Retained Widget Stack:**
   - Alongside hybrid WebViews, SYRUP maintains full native Rust rendering (`syrup-graphics`, `syrup-opengl`) and retained widgets (`syrup-gui-basics`, `syrup-animation`):
     - Primary unified **`wgpu`** vector renderer + SIMD-vectorized CPU software fallback + explicit **`syrup-opengl`** (desktop OpenGL & OpenGL ES) + optional OS-native Direct2D (with CPU backup image) and CoreGraphics paths.
     - HarfBuzz-compatible Unicode text shaping with full **Variable Fonts** (weight, width, slant axes).
     - Built-in PNG, JPEG, GIF, and headless SVG codecs (zero UI dependency at build time).
     - Retained widgets with `LookAndFeel` theming, spring/VBlank animations, native platform accessibility hooks, touch/trackpad gestures (plus legacy multi-touch opt-in), and reactive ValueTree undo/redo state.
3. **Real-Time-Safe DSP & MIDI Architecture:**
   - Audio callbacks execute strictly lock-free and allocation-free, guarded by denormal protection (`ScopedNoDenormals`) and `snapToZero`.
   - `syrup-dsp` uses a sample-rate- and channel-agnostic `ProcessSpec`/`ProcessContext` architecture with `SIMDRegister`, pluggable FFT backends (pure-Rust fallback + opt-in FFTW shared/static + opt-in Intel MKL), wait-free fixed-latency and non-uniform partitioned convolution (`loadImpulseResponse`), FIR/IIR/SVF filters, oversampling, fast math, oscillators, phaser, and `atome`'s built-in effect suite.
   - MIDI supports MIDI 1.0, MPE, Universal MIDI Packets (UMP / MIDI 2.0), and MIDI-CI across CoreMIDI, WinMM, WinRT BLE MIDI, Windows MIDI Services 2.0, ALSA, iOS, and Android.
4. **Rust-Native Build, Asset & Packaging Toolchain (`syrup-cli` + `syrup-build`):**
   - Replaces external C++/CMake project generators with `cargo syrup` (`syrup-cli`) and `syrup-build` proc-macros/build helpers for single-command bundling (`.vst3`, `.clap`, `.component`, `.appex`, `.lv2`, `.aaxplugin`, Unity, Standalone, iOS, Android), headless compile-time binary asset embedding, multi-processor-per-binary metadata, and multi-OS CI/Docker verification.

## Consequences

- **Positive:** Developers get Tauri's developer ergonomics and plug-and-play `@syrup/ui` components while guaranteeing clean compilation and runtime stability inside VST3, CLAP, AU, AUv3, LV2, and AAX hosts—plus full native Rust GUI rendering when WebViews are undesired.
- **Negative:** Maintaining parity between the Tauri Standalone host adapter and the `wry` child-webview plugin adapter requires disciplined IPC abstraction and per-OS host testing (especially Linux X11/Wayland compositor quirks).

## Alternatives Considered

- **Full `tauri::App` inside plugin binaries:** Technically infeasible inside DAW hosts because `tauri::App` owns the OS event loop and cannot run multiple instances inside a single host process.
- **Localhost browser popup only:** Rejected as primary path because DAW users expect inline embedded plugin windows; out-of-process dev/preview remains trivially supported via the same bridge.
- **Native Rust GUI only (no WebView / `@syrup/ui`):** Rejected because hybrid web UIs and plug-and-play components dramatically speed up plugin UI development and are explicitly required.

## Source Files

- [docs/architecture.md](../architecture.md)
- [docs/modules.md](../modules.md)
- [docs/plugin-formats.md](../plugin-formats.md)
- [README.md](../../README.md)
