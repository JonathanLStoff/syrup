---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-parametric-eq
blocked_by: ['@example-parametric-eq-dsp', '@vst3-export', '@clap-export', '@syrup-ui-controls', '@syrup-ui-visualizers']
---

# Build the Multi-Band Parametric EQ interface and bundles

**TLDR:** The window and installable files of the Multi-Band Parametric EQ example plugin.

## Scope

Part of `example-parametric-eq`, which holds the full goal and references.

- [x] **UI (`@syrup/ui` WebView)**: Interactive draggable band nodes overlaid on `<syrup-spectrum>`, `<syrup-knob>` precision controls for selected band (freq/gain/Q/slope), and solo-band audition.
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Spectrum analyzer resolution**: Should the EQ overlay default to a 4096-point Hann-windowed FFT with 3 dB/oct pink tilt and configurable decay/freeze?

➡️ Yes — 4096-point Hann FFT with 3 dB/oct tilt and a freeze toggle streamed over the binary telemetry channel.

---

❓ **Q2** - **Solo**: Should solo work only while the window is open, and never be saved in the session?

➡️ Yes. Nobody can then export a song with one band soloed by accident.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
