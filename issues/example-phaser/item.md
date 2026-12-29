---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Multi-Stage All-Pass Phaser example plugin

## Goal

Create a real-time **Multi-Stage All-Pass Phaser** example plugin (`examples/plugins/phaser`) — Modulation Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-graphics`).

## Scope

- **DSP**: Uses `syrup-dsp`'s `Phaser` building block extended with selectable 4/6/8/12-stage all-pass cascades, center frequency, sweep range, LFO rate/waveform/stereo phase offset, feedback polarity, and dry/wet mix.
- **UI (Native Rust)**: Animated notch-frequency sweep visualizer rendered in `syrup-graphics` with `syrup-animation`, stage-count selector, and rotary controls.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-phaser-dsp`: Build the Multi-Stage All-Pass Phaser audio engine
- `example-phaser-ui`: Build the Multi-Stage All-Pass Phaser interface and bundles
