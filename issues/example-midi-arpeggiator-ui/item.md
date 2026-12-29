---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-midi-arpeggiator
blocked_by: ['@example-midi-arpeggiator-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@midi-device-io']
---

# Build the MIDI Arpeggiator & Chord Generator interface and bundles

**TLDR:** The window and installable files of the MIDI Arpeggiator & Chord Generator example plugin.

## Scope

Part of `example-midi-arpeggiator`, which holds the full goal and references.

- [ ] **UI (`@syrup/ui` WebView)**: Step-pattern grid, `<syrup-keyboard>` showing held & generated notes live, `<syrup-knob>` rate/swing/gate controls, `<syrup-select>` pattern/scale pickers, and `<syrup-preset-bar>`.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Standalone MIDI preview synth**: When running as a Standalone app (no DAW synth downstream), should the arpeggiator include an optional internal test-tone synth toggle in addition to hardware/virtual MIDI output?

➡️ Yes — route MIDI to selected output devices and include an opt-in internal sine/pluck preview toggle for quick standalone testing.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
