---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-multimode-filter
blocked_by: ['@example-multimode-filter-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers', '@animation-crate']
---

# Build the Analog-Modeled Multimode Filter interface and bundles

**TLDR:** The window and installable files of the Analog-Modeled Multimode Filter example plugin.

## Scope

Part of `example-multimode-filter`, which holds the full goal and references.

- [ ] **UI (Native Rust)**: Interactive cutoff/resonance XY pad, live filter response curve rendered in `syrup-graphics`, modulation depth rings, and `LookAndFeel` rotary knobs.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **XY pad axes**: Should the pad be fixed to cutoff across and resonance up?

➡️ Yes. That is the common layout, and it matches the curve behind it.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
