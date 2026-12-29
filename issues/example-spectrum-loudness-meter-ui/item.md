---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [gui]
parent: example-spectrum-loudness-meter
blocked_by: ['@example-spectrum-loudness-meter-dsp', '@vst3-export', '@clap-export', '@basic-widgets', '@native-visualizers', '@wgsl-shader-api', '@accessibility-hooks']
---

# Build the Spectrum Analyzer & LUFS Loudness Meter interface and bundles

**TLDR:** The window and installable files of the Spectrum Analyzer & LUFS Loudness Meter example plugin.

## Scope

Part of `example-spectrum-loudness-meter`, which holds the full goal and references.

- [ ] **UI (Native Rust)**: High-FPS GPU-accelerated (`wgpu`) spectrum + goniometer + peak-hold LUFS bargraphs in `syrup-graphics`, resizable layout, and accessible numeric readouts (`syrup-gui-basics`).
- [ ] Bundles for CLAP, VST3, LV2, AU, AUv3 and Standalone, each added when its export ticket is done

## Facts

- The AU and AUv3 bundles need a Mac.

## Design questions

❓ **Q1** - **Loudness target**: Should the target line default to -14 LUFS, with -16 and -23 presets?

➡️ Yes. These cover common streaming and broadcast targets.

---

❓ **Q2** - **Too loud**: Should a loudness bar turn red when it is more than 1 LU above the target?

➡️ Yes.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T23:04:58Z · @claude

The window works with all displays and tools. Left: numbers that screen readers can read (needs accessibility-hooks), and AU and AUv3 bundles.

### 2026-12-29T01:27:08Z · @claude

Screen readers can read all numbers now. Left: AU and AUv3 bundles.
