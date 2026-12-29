---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [midi, rt-safety]
parent: example-midi-arpeggiator
blocked_by: ['@example-workspace-scaffold', '@midi-event-buffer', '@workgroups-playhead']
---

# Build the MIDI Arpeggiator & Chord Generator audio engine

**TLDR:** The sound part of the MIDI Arpeggiator & Chord Generator example plugin.

## Scope

Part of `example-midi-arpeggiator`, which holds the full goal and references.

- [ ] **MIDI Engine**: Sample-accurate host-transport-synced arpeggiator (Up, Down, Up/Down, Random, Played-order), 1–4 octave range, note rate divisions, swing, gate length, latch/hold mode, scale/chord quantizer, and MIDI 1.0 + MPE + UMP pass-through/generation.
- [ ] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Host stopped**: When the DAW transport is stopped, should the arpeggiator still run on its own clock at the last known tempo?

➡️ Yes. Players expect it to respond while the song is stopped.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
