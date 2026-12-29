---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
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

- [x] **DSP**: Dual-mode engine combining a lush stereo algorithmic FDN/plate reverb (size, decay, pre-delay, damping, modulation, width) and `syrup-dsp`'s wait-free partitioned `Convolution` engine with drag-and-drop WAV/FLAC/AIFF impulse response loading (`loadImpulseResponse`).
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Bundled factory impulse responses**: Should the plugin embed 3 small royalty-free synthesized IRs (Room, Hall, Plate) via `syrup-build` `BinaryData` so convolution works immediately out of the box?

➡️ Yes — embed 3 compact procedural/royalty-free IRs via `BinaryData` plus custom user IR file loading.

---

❓ **Q2** - **IR in sessions**: Should a loaded impulse response be stored inside the session when it is under 5 MB, and as a path otherwise?

➡️ Yes. Most sessions then move between computers without missing files.

---

❓ **Q3** - **No file loaded**: If "Your file" is chosen and no file is loaded, should the convolution be silent?

➡️ Yes. The window says so. Playing the hall would hide the missing file.

---

❓ **Q4** - **Longest impulse**: Should impulse responses be limited to 30 seconds?

➡️ Yes. That covers the largest halls and keeps the processor load low.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T03:10:43Z · @claude

Built and measured with a test program: decay times within 10 percent from 0.5 to 8 seconds, both engines equally loud, the same sound at every block size, no memory use while playing, loaded files saved and restored. The CLAP, VST3 and AAX validators pass on Windows. Not run in a real DAW yet.
