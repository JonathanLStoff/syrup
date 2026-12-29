---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Multi-Band Parametric EQ example plugin

## Goal

Create a real-time **8-Band Parametric EQ** example plugin (`examples/plugins/parametric-eq`) — EQ/Filtering Example 1 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **DSP**: 8 independent biquad/SVF bands (bell, low/high shelf, low/high cut 6–48 dB/oct, notch), stereo or Mid/Side per-band placement, output trim, and pre/post real-time FFT spectrum analysis via `syrup-dsp`.
- **UI (`@syrup/ui` WebView)**: Interactive draggable band nodes overlaid on `<syrup-spectrum>`, `<syrup-knob>` precision controls for selected band (freq/gain/Q/slope), and solo-band audition.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-parametric-eq-dsp`: Build the Multi-Band Parametric EQ audio engine
- `example-parametric-eq-ui`: Build the Multi-Band Parametric EQ interface and bundles
