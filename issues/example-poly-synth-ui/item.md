---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-poly-synth
blocked_by: ['@example-poly-synth-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Polyphonic MPE Subtractive Synth interface and bundles

**TLDR:** The window and installable files of the Polyphonic MPE Subtractive Synth example plugin.

## Scope

Part of `example-poly-synth`, which holds the full goal and references.

- [ ] **UI (`@syrup/ui` WebView)**: Full `@syrup/ui` showcase featuring `<syrup-knob>`, `<syrup-adsr>`, `<syrup-scope>`, `<syrup-keyboard>`, `<syrup-preset-bar>`, and modulation routing toggles.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Panel layout**: Should the whole synth fit on one page with no tabs?

➡️ Yes. It shows every component at once.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T03:14:43Z · @claude

The window opens in the standalone app with all controls, both envelopes and the keyboard. Left: checking the window with sound, the presets, the validators and the bundles.
