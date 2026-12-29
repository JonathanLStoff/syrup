---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, vst3, clap, au, gui]
---

# Build Stereo Tape & Ping-Pong Delay example plugin

## Goal

Create a real-time **Stereo Tape & Ping-Pong Delay** example plugin (`examples/plugins/stereo-delay`) — Time/Spatial Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-animation`).

## Scope

- **DSP**: Dual interpolated delay lines (fractional delay via `syrup-audio-basics` interpolators), host-tempo sync (note divisions + dotted/triplet) or free ms mode, stereo/ping-pong routing, tape saturation & wow/flutter modulation in the feedback path, HP/LP feedback filters, and input-driven ducking.
- **UI (Native Rust)**: `syrup-gui-basics` controls, animated tape-reel/tap visualizer driven by `syrup-animation` (`VBlankAnimatorUpdater`), and stereo feedback meters.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-stereo-delay-dsp`: Build the Stereo Tape & Ping-Pong Delay audio engine
- `example-stereo-delay-ui`: Build the Stereo Tape & Ping-Pong Delay interface and bundles
