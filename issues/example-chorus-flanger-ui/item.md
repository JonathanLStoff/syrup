---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-chorus-flanger
blocked_by: ['@example-chorus-flanger-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Stereo Chorus & Flanger interface and bundles

**TLDR:** The window and installable files of the Stereo Chorus & Flanger example plugin.

## Scope

Part of `example-chorus-flanger`, which holds the full goal and references.

- [x] **UI (`@syrup/ui` WebView)**: Mode switch, `<syrup-knob>` bank, live LFO phase visualizer, `<syrup-scope>` stereo output display, and factory presets.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Voice display**: Should the LFO view show one moving dot per chorus voice?

➡️ Yes. It shows what the voice count does.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
