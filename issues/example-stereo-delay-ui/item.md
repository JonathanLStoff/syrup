---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-stereo-delay
blocked_by: ['@example-stereo-delay-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers', '@animation-crate']
---

# Build the Stereo Tape & Ping-Pong Delay interface and bundles

## Scope

Part of `example-stereo-delay`, which holds the full goal and references.

- [ ] **UI (Native Rust)**: `syrup-gui-basics` controls, animated tape-reel/tap visualizer driven by `syrup-animation` (`VBlankAnimatorUpdater`), and stereo feedback meters.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

None: the controls are listed in the scope and use stock component behavior.
