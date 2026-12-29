---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-compressor
blocked_by: ['@example-compressor-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Compressor interface and bundles

**TLDR:** The window and installable files of the Compressor example plugin.

## Scope

Part of `example-compressor`, which holds the full goal and references.

- [x] **UI (`@syrup/ui` WebView)**: `<syrup-knob>` controls, `<syrup-meter>` input/output/gain-reduction bars, transfer-curve visualization, and `<syrup-preset-bar>` with factory presets.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Transfer curve editing**: Should the transfer curve be draggable for threshold and ratio, not only a display?

➡️ Yes. It shows two-way binding between a custom web control and parameters.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T19:33:43Z · @claude

The window and CLAP, LV2, VST3, AAX and app bundles are done. Left: AU and AUv3 bundles.
