---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-waveshaper-crusher
blocked_by: ['@example-waveshaper-crusher-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers', '@undo-manager']
---

# Build the Custom Waveshaper & Bitcrusher interface and bundles

**TLDR:** The window and installable files of the Custom Waveshaper & Bitcrusher example plugin.

## Scope

Part of `example-waveshaper-crusher`, which holds the full goal and references.

- [x] **UI (Native Rust)**: Interactive draggable spline curve editor rendered via `syrup-graphics` with live input/output ball indicator, undo/redo buttons wired to `syrup-data-structures`, and native sliders.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Curve editor undo/redo integration**: Should every transfer-curve breakpoint drag commit a single coalesced `UndoManager` transaction in `ValueTree` so Ctrl+Z / Cmd+Z works cleanly inside the plugin?

➡️ Yes — coalesce pointer drags into one `UndoManager` transaction to showcase `syrup-data-structures` undo/redo in a real plugin.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T22:56:12Z · @claude

The window and CLAP, LV2, VST3, AAX and app bundles are done. Left: AU and AUv3 bundles.
