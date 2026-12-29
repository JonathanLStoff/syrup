---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [midi, vst3, clap, au, gui]
---

# Build MIDI Arpeggiator & Chord Generator example plugin

## Goal

Create a real-time **MIDI Arpeggiator & Chord Generator** example plugin (`examples/plugins/midi-arpeggiator`) — MIDI/Utility Example 1 of 2 — compiling as a MIDI FX plugin (CLAP, VST3, AU, AUv3, LV2, Standalone) with a Tauri v2 / `wry` + `@syrup/ui` hybrid WebView interface.

## Scope

- **MIDI Engine**: Sample-accurate host-transport-synced arpeggiator (Up, Down, Up/Down, Random, Played-order), 1–4 octave range, note rate divisions, swing, gate length, latch/hold mode, scale/chord quantizer, and MIDI 1.0 + MPE + UMP pass-through/generation.
- **UI (`@syrup/ui` WebView)**: Step-pattern grid, `<syrup-keyboard>` showing held & generated notes live, `<syrup-knob>` rate/swing/gate controls, `<syrup-select>` pattern/scale pickers, and `<syrup-preset-bar>`.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-midi-arpeggiator-dsp`: Build the MIDI Arpeggiator & Chord Generator audio engine
- `example-midi-arpeggiator-ui`: Build the MIDI Arpeggiator & Chord Generator interface and bundles
