---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Algorithmic & Convolution Reverb example plugin

## Goal

Create a real-time **Algorithmic & Convolution Reverb** example plugin (`examples/plugins/reverb`) — Time/Spatial Example 1 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **DSP**: Dual-mode engine combining a lush stereo algorithmic FDN/plate reverb (size, decay, pre-delay, damping, modulation, width) and `syrup-dsp`'s wait-free partitioned `Convolution` engine with drag-and-drop WAV/FLAC/AIFF impulse response loading (`loadImpulseResponse`).
- **UI (`@syrup/ui` WebView)**: Mode switch (Algorithmic / Convolution / Blend), IR file picker & waveform preview, `<syrup-knob>` parameter bank, and `<syrup-preset-bar>`.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-reverb-dsp`: Build the Algorithmic & Convolution Reverb audio engine
- `example-reverb-ui`: Build the Algorithmic & Convolution Reverb interface and bundles
