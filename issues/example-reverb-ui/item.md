---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-reverb
blocked_by: ['@example-reverb-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Algorithmic & Convolution Reverb interface and bundles

## Scope

Part of `example-reverb`, which holds the full goal and references.

- [x] **UI (`@syrup/ui` WebView)**: Mode switch (Algorithmic / Convolution / Blend), IR file picker & waveform preview, `<syrup-knob>` parameter bank, and `<syrup-preset-bar>`.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Dropped files**: Should files dropped on the window be limited to 3 MB, with the button for larger ones?

➡️ Yes. The page has to send dropped files as text, and most impulse responses are smaller.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T03:10:43Z · @claude

The window works in the standalone app. Dropping was checked with a simulated drop inside the page, not with a real mouse. Left: AU and AUv3 bundles.
