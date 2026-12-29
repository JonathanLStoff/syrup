---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [gui]
---

# Tauri v2 Standalone, wry Plugin WebView Bridge & @syrup/ui Components

## Goal

Deliver SYRUP's signature hybrid web UI stack (`syrup-gui-extra` + `@syrup/ui`): full **Tauri v2** for Standalone apps across all 5 platforms, **`wry` child-webview** embedding inside every DAW plugin format (CLAP, VST3, AU, AUv3, LV2, AAX), one shared Rust↔JS IPC bridge & `syrup://` asset protocol, and a plug-and-play audio Web Component library (`@syrup/ui`).

## Scope

- **Dual-Host WebView Runtime (`syrup-gui-extra` / `WebBrowserComponent`)**:
  - **Standalone (Windows, macOS, Linux, iOS, Android)**: Full Tauri v2 application shell.
  - **DAW Plugin Formats (CLAP, VST3, AU, AUv3, LV2, AAX, VST2)**: Tauri's `wry` embedded via `WebViewBuilder::new_as_child` directly into DAW-supplied native handles (`HWND`, `NSView`, `UIView`, X11/GTK) with zero event-loop conflicts and safe multi-instance lifecycles.
  - **OS Engines**: Edge Chromium WebView2 (Windows, with optional static loader feature `webview2-static`), WKWebView (macOS/iOS), WebKitGTK 4.1/4.0 (Linux), Android WebView (Android).
- **Unified Rust↔JS Bridge & Resource Provider**:
  - `evaluateJavascript()`, `emitEventIfBrowserIsVisible()`, `withNativeIntegrationEnabled`, `withEventListener`, `withResourceProvider` (`syrup://` serving bundled HTML/JS/CSS/WASM from `BinaryData`), `withInitialisationData`, `withUserScript`.
  - Parameter attachments: `WebSliderParameterAttachment`, `WebComboBoxParameterAttachment`, `WebToggleButtonParameterAttachment`, plus high-rate binary/ring-buffer telemetry channels for meters/scopes/FFT (avoiding JSON overhead for 60 fps audio visualization).
- **Plug-and-Play `@syrup/ui` Audio Web Components**:
  - Zero-dependency standard Custom Elements usable in plain HTML, React, Svelte, Vue, or Solid:
    - Controls: `<syrup-knob>`, `<syrup-slider>`, `<syrup-toggle>`, `<syrup-select>`, `<syrup-xy-pad>`, `<syrup-adsr>`, `<syrup-keyboard>`, `<syrup-preset-bar>`.
    - Visualizers: `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>`.
  - Declarative `param="cutoff"` attribute auto-binding to SYRUP `AudioProcessor` parameters (drag gestures, double-click reset, fine-tune modifier, DAW automation begin/end gesture notifications).

## Architecture References

- [ADR-0003](../../docs/adr/0003-graphics-webview-dsp-and-tooling.md)
- [docs/plugin-formats.md](../../docs/plugin-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `webview-plugin-host`: Embed a WebView inside plugin editors
- `tauri-standalone-shell`: Run standalone apps on Tauri v2
- `js-bridge-resources`: Build the Rust to JavaScript bridge and syrup:// assets
- `telemetry-channel`: Stream meter and scope data to the WebView
- `web-parameter-attachments`: Bind web controls to plugin parameters
- `syrup-ui-controls`: Build the @syrup/ui control components
- `syrup-ui-visualizers`: Build the @syrup/ui meter, scope and spectrum
