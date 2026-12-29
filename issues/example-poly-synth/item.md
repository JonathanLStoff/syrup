---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, midi, vst3, clap, au, gui]
---

# Build Polyphonic MPE Subtractive Synth example plugin

## Goal

Create a real-time **Polyphonic MPE Subtractive Synthesizer** example plugin (`examples/plugins/poly-synth`) — Instruments Example 1 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **DSP**: Up to 16-voice polyphonic synth built on `syrup-audio-basics` `Synthesiser` / `MPESynthesiser`: dual band-limited oscillators (`Oscillator` saw/square/triangle/sine + sub/noise), ZDF SVF filter, dual ADSR envelopes (amp + filter/mod), 2 LFOs, per-note MPE pitch-bend/slide/pressure + MIDI 2.0 UMP support, and built-in chorus/delay FX tail.
- **UI (`@syrup/ui` WebView)**: Full `@syrup/ui` showcase featuring `<syrup-knob>`, `<syrup-adsr>`, `<syrup-scope>`, `<syrup-keyboard>`, `<syrup-preset-bar>`, and modulation routing toggles.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-poly-synth-dsp`: Build the Polyphonic MPE Subtractive Synth audio engine
- `example-poly-synth-ui`: Build the Polyphonic MPE Subtractive Synth interface and bundles
