---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, midi, vst3, clap, au, gui]
---

# Build Multi-Sample Instrument Sampler example plugin

## Goal

Create a real-time **Multi-Sample Instrument Sampler** example plugin (`examples/plugins/multisampler`) — Instruments Example 2 of 2 — compiling to CLAP, VST3, AU, AUv3, LV2, and Standalone with a Native Rust GUI (`syrup-gui-basics` + `syrup-audio-utils`).

## Scope

- **DSP**: Polyphonic sampler built on `SamplerSound` / `SamplerVoice` and `syrup-audio-formats`, supporting WAV/FLAC/AIFF/OGG/MP3 sample loading, keyzone & velocity-layer mapping, loop start/end with crossfade, high-quality `WindowedSincInterpolator` pitch transposition, amp/filter ADSR, and embedded default sample set via `BinaryData`.
- **UI (Native Rust)**: Waveform display with draggable start/end/loop markers (`syrup-audio-utils`), interactive keyzone map, on-screen MIDI keyboard component, and sample drag-and-drop.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `example-multisampler-dsp`: Build the Multi-Sample Instrument Sampler audio engine
- `example-multisampler-ui`: Build the Multi-Sample Instrument Sampler interface and bundles
