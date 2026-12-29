---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Compressor example plugin

## Goal

Create a real-time **Compressor** example plugin (`examples/plugins/compressor`) — Dynamics Example 1 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **DSP**: Feed-forward/feed-back VCA-style stereo compressor with threshold, ratio, attack, release, soft/hard knee, auto-makeup gain, dry/wet parallel mix, sidechain high-pass filter, and external sidechain bus support.
- **UI (`@syrup/ui` WebView)**: `<syrup-knob>` controls, `<syrup-meter>` input/output/gain-reduction bars, transfer-curve visualization, and `<syrup-preset-bar>` with factory presets.
- **RT-Safety**: Zero allocations/locks on the audio thread, parameter smoothing, full state save/restore.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-compressor-dsp`: Build the Compressor audio engine
- `example-compressor-ui`: Build the Compressor interface and bundles
