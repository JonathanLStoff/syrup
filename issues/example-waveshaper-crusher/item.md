---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Custom Waveshaper & Bitcrusher example plugin

## Goal

Create a real-time **Custom Waveshaper & Bitcrusher** example plugin (`examples/plugins/waveshaper-crusher`) — Saturation/Distortion Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-graphics`).

## Scope

- **DSP**: Editable breakpoint waveshaper transfer curve (serialized in `ValueTree` with undo/redo!), bit-depth quantizer (1–24 bit with optional dither), sample-rate decimator (`ZeroOrderHoldInterpolator` + optional anti-aliasing filter), foldback distortion, and mix.
- **UI (Native Rust)**: Interactive draggable spline curve editor rendered via `syrup-graphics` with live input/output ball indicator, undo/redo buttons wired to `syrup-data-structures`, and native sliders.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-waveshaper-crusher-dsp`: Build the Custom Waveshaper & Bitcrusher audio engine
- `example-waveshaper-crusher-ui`: Build the Custom Waveshaper & Bitcrusher interface and bundles
