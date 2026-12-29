---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-reverb
blocked_by: ['@example-reverb-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Algorithmic & Convolution Reverb interface and bundles

## Scope

Part of `example-reverb`, which holds the full goal and references.

- [ ] **UI (`@syrup/ui` WebView)**: Mode switch (Algorithmic / Convolution / Blend), IR file picker & waveform preview, `<syrup-knob>` parameter bank, and `<syrup-preset-bar>`.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

None: the controls are listed in the scope and use stock component behavior.
