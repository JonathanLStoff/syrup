---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-limiter-gate
blocked_by: ['@example-limiter-gate-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers']
---

# Build the True-Peak Limiter & Noise Gate interface and bundles

**TLDR:** The window and installable files of the True-Peak Limiter & Noise Gate example plugin.

## Scope

Part of `example-limiter-gate`, which holds the full goal and references.

- [x] **UI (Native Rust)**: `syrup-gui-basics` rotary sliders, ceiling/threshold meters, real-time scrolling gain-reduction trace rendered via `syrup-graphics`, and custom `LookAndFeel` theme.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Trace length**: Should the gain-reduction trace show the last 5 seconds by default?

➡️ Yes. It is long enough to see release behavior.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T22:48:45Z · @claude

The window and CLAP, LV2, VST3, AAX and app bundles are done. Left: AU and AUv3 bundles.
