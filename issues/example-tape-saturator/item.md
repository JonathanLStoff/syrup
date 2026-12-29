---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Oversampled Tape & Tube Saturator example plugin

## Goal

Create a real-time **Oversampled Tape & Tube Saturator** example plugin (`examples/plugins/tape-saturator`) — Saturation/Distortion Example 1 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **DSP**: Selectable Tape / Triode / Pentode saturation curves with asymmetric bias, pre/post emphasis tilt EQ, `syrup-dsp` `Oversampling` (1x/2x/4x/8x with host latency reporting), DC blocker, auto-gain compensation, and wet/dry mix.
- **UI (`@syrup/ui` WebView)**: `<syrup-knob>` drive/bias/tone controls, VU-style `<syrup-meter>`, oversampling `<syrup-select>`, harmonic transfer curve preview, and `<syrup-preset-bar>`.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-tape-saturator-dsp`: Build the Oversampled Tape & Tube Saturator audio engine
- `example-tape-saturator-ui`: Build the Oversampled Tape & Tube Saturator interface and bundles
