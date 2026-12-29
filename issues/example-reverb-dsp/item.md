---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-reverb
blocked_by: ['@example-workspace-scaffold', '@partitioned-convolution', '@dsp-dynamics-delay', '@binary-asset-embedding']
---

# Build the Algorithmic & Convolution Reverb audio engine

**TLDR:** The sound part of the Algorithmic & Convolution Reverb example plugin.

## Scope

Part of `example-reverb`, which holds the full goal and references.

- [ ] **DSP**: Dual-mode engine combining a lush stereo algorithmic FDN/plate reverb (size, decay, pre-delay, damping, modulation, width) and `syrup-dsp`'s wait-free partitioned `Convolution` engine with drag-and-drop WAV/FLAC/AIFF impulse response loading (`loadImpulseResponse`).
- [ ] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Bundled factory impulse responses**: Should the plugin embed 3 small royalty-free synthesized IRs (Room, Hall, Plate) via `syrup-build` `BinaryData` so convolution works immediately out of the box?

➡️ Yes — embed 3 compact procedural/royalty-free IRs via `BinaryData` plus custom user IR file loading.

---

❓ **Q2** - **IR in sessions**: Should a loaded impulse response be stored inside the session when it is under 5 MB, and as a path otherwise?

➡️ Yes. Most sessions then move between computers without missing files.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
