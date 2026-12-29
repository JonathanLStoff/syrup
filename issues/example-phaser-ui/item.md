---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-phaser
blocked_by: ['@example-phaser-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers', '@animation-crate']
---

# Build the Multi-Stage All-Pass Phaser interface and bundles

**TLDR:** The window and installable files of the Multi-Stage All-Pass Phaser example plugin.

## Scope

Part of `example-phaser`, which holds the full goal and references.

- [x] **UI (Native Rust)**: Animated notch-frequency sweep visualizer rendered in `syrup-graphics` with `syrup-animation`, stage-count selector, and rotary controls.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Notch display**: Should the display show the real frequency response of the current stages, not a decorative animation?

➡️ Yes. It helps users hear and see the same thing.

---

❓ **Q2** - **Two curves**: Should the window show the response of the right channel as a second, paler curve?

➡️ Yes. The stereo offset is then visible.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T22:48:45Z · @claude

The window and CLAP, LV2, VST3, AAX and app bundles are done. Left: AU and AUv3 bundles.
