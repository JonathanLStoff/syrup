---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Spectrum Analyzer & LUFS Loudness Meter example plugin

## Goal

Create a real-time **Spectrum Analyzer & LUFS Loudness Meter** example plugin (`examples/plugins/spectrum-loudness-meter`) — MIDI/Utility Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-graphics`).

## Scope

- **DSP / Metering**: ITU-R BS.1770-4 / EBU R128 loudness metering (Momentary, Short-Term, Integrated LUFS, Loudness Range LRA), 4x oversampled True-Peak (dBTP), stereo phase correlation & goniometer/vectorscope, real-time multi-resolution FFT spectrum analyzer, and basic utility controls (gain, phase invert, L/R swap, mono sum, M/S audition).
- **UI (Native Rust)**: High-FPS GPU-accelerated (`wgpu`) spectrum + goniometer + peak-hold LUFS bargraphs in `syrup-graphics`, resizable layout, and accessible numeric readouts (`syrup-gui-basics`).

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-spectrum-loudness-meter-dsp`: Build the Spectrum Analyzer & LUFS Loudness Meter audio engine
- `example-spectrum-loudness-meter-ui`: Build the Spectrum Analyzer & LUFS Loudness Meter interface and bundles
