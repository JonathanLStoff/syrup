---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: normal
epic: platforms-cli-ci
labels: [dsp, gui, infra]
---

# WebAssembly (WASM) and AudioWorklet target for browser DAWs and interactive web demos

## Goal

Add a **WebAssembly (`wasm32-unknown-unknown`) + AudioWorklet** compilation target so any SYRUP plugin's headless DSP core + `@syrup/ui` Web Components (or `wgpu` WebGPU canvas) compiles straight to the browser for interactive web demos, docs playgrounds, and WebCLAP/WAM browser DAWs.

## Scope

- **WASM AudioWorklet Runtime (`syrup-audio-plugin-client` behind `format-wasm`)**:
  - Zero-copy `SharedArrayBuffer` / ring-buffer audio & parameter bridge between the browser main thread (`@syrup/ui`) and the `AudioWorkletProcessor` running SYRUP's compiled Rust `AudioProcessor`.
  - Clean fallback mode when cross-origin isolation (`COOP`/`COEP`) is unavailable.
- **Browser Standards & Packaging (`cargo syrup bundle --format wasm`)**:
  - Generate ready-to-embed ES module + `.wasm` + Worklet JS loader compatible with Web Audio API, WebCLAP / WAM hosts, and direct embedding into SYRUP's GitHub Pages documentation site!
  - Full WebMIDI support wired to SYRUP's MIDI event buffer.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `wasm-ci-check`: Keep the headless crates building for wasm32
- `wasm-audioworklet-runtime`: Run a SYRUP processor inside an AudioWorklet
- `wasm-bundle-loader`: Bundle a plugin for the browser with cargo syrup
