---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-tape-saturator
blocked_by: ['@example-tape-saturator-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Oversampled Tape & Tube Saturator interface and bundles

**TLDR:** The window and installable files of the Oversampled Tape & Tube Saturator example plugin.

## Scope

Part of `example-tape-saturator`, which holds the full goal and references.

- [x] **UI (`@syrup/ui` WebView)**: `<syrup-knob>` drive/bias/tone controls, VU-style `<syrup-meter>`, oversampling `<syrup-select>`, harmonic transfer curve preview, and `<syrup-preset-bar>`.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **VU calibration**: Should 0 VU equal -18 dBFS?

➡️ Yes. That is a common studio reference.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T19:42:46Z · @claude

The window and CLAP, LV2, VST3, AAX and app bundles are done. Left: AU and AUv3 bundles.
