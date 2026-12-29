---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-multisampler
blocked_by: ['@example-multisampler-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers', '@audio-gui-widgets']
---

# Build the Multi-Sample Instrument Sampler interface and bundles

**TLDR:** The window and installable files of the Multi-Sample Instrument Sampler example plugin.

## Scope

Part of `example-multisampler`, which holds the full goal and references.

- [ ] **UI (Native Rust)**: Waveform display with draggable start/end/loop markers (`syrup-audio-utils`), interactive keyzone map, on-screen MIDI keyboard component, and sample drag-and-drop.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Dropping several files**: When several files are dropped, should they map automatically by note names in the file names, else one key each?

➡️ Yes. Most libraries can be loaded without manual mapping.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
