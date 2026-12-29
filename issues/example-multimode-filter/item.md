---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Analog-Modeled Multimode Filter example plugin

## Goal

Create a real-time **Analog-Modeled Multimode Filter** example plugin (`examples/plugins/multimode-filter`) — EQ/Filtering Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-graphics`).

## Scope

- **DSP**: Zero-delay-feedback (ZDF) state-variable & 4-pole ladder filters (LP/HP/BP/Notch), nonlinear resonance saturation, 2x oversampling, built-in tempo-synced LFO + audio-triggered envelope follower modulating cutoff, and MIDI key-tracking.
- **UI (Native Rust)**: Interactive cutoff/resonance XY pad, live filter response curve rendered in `syrup-graphics`, modulation depth rings, and `LookAndFeel` rotary knobs.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-multimode-filter-dsp`: Build the Analog-Modeled Multimode Filter audio engine
- `example-multimode-filter-ui`: Build the Analog-Modeled Multimode Filter interface and bundles
