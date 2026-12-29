---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: normal
labels: [dsp, vst3, clap, au, gui]
---

# Example Plugins Showcase (2 Per Category)

## Goal

Build **14 real, production-grade example audio plugins** — **2 plugins for each of the 7 core audio plugin categories** (Dynamics, Time/Spatial, EQ/Filtering, Modulation, Saturation/Distortion, Instruments/Synths, and MIDI/Metering) — demonstrating SYRUP end-to-end across Tier 1 formats (CLAP, VST3, AU, AUv3, LV2, Standalone).

## Scope (2 Per Category = 14 Plugins)

1. **Dynamics**: Compressor (`@syrup/ui` WebView) + True-Peak Limiter & Gate (Native Rust GUI)
2. **Time & Spatial**: Algorithmic & Convolution Reverb (`@syrup/ui` WebView) + Stereo Tape/Ping-Pong Delay (Native Rust GUI)
3. **EQ & Filtering**: 8-Band Parametric EQ (`@syrup/ui` WebView) + Analog-Modeled Multimode Filter (Native Rust GUI)
4. **Modulation**: Stereo Chorus & Flanger (`@syrup/ui` WebView) + Multi-Stage All-Pass Phaser (Native Rust GUI)
5. **Saturation & Distortion**: Oversampled Tape & Tube Saturator (`@syrup/ui` WebView) + Custom Waveshaper & Bitcrusher (Native Rust GUI)
6. **Instruments & Synthesis**: Polyphonic MPE Subtractive Synth (`@syrup/ui` WebView) + Multi-Sample Instrument Sampler (Native Rust GUI)
7. **MIDI & Metering/Utility**: MIDI Arpeggiator & Chord Generator (`@syrup/ui` WebView) + Spectrum Analyzer & LUFS Loudness Meter (Native Rust GUI)

Each category pairs one **Tauri v2 / `wry` + `@syrup/ui`** plugin with one **Native Rust (`syrup-gui-basics`)** plugin so every category exercises both UI architectures and proves format compilation across DAWs and Standalone.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-workspace-scaffold`: Set up the example plugins workspace
