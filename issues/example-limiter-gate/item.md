---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build True-Peak Limiter & Noise Gate example plugin

## Goal

Create a real-time **True-Peak Limiter & Noise Gate** example plugin (`examples/plugins/limiter-gate`) — Dynamics Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-graphics`).

## Scope

- **DSP**: 4x oversampled true-peak brickwall limiter with lookahead (reporting latency accurately to the host) paired with a hysteresis noise gate/expander (threshold, range, attack, hold, release).
- **UI (Native Rust)**: `syrup-gui-basics` rotary sliders, ceiling/threshold meters, real-time scrolling gain-reduction trace rendered via `syrup-graphics`, and custom `LookAndFeel` theme.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-limiter-gate-dsp`: Build the True-Peak Limiter & Noise Gate audio engine
- `example-limiter-gate-ui`: Build the True-Peak Limiter & Noise Gate interface and bundles
