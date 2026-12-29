---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-compressor
blocked_by: ['@example-workspace-scaffold', '@dsp-dynamics-delay', '@dsp-filters']
---

# Build the Compressor audio engine

**TLDR:** The sound part of the Compressor example plugin.

## Scope

Part of `example-compressor`, which holds the full goal and references.

- [x] **DSP**: Feed-forward/feed-back VCA-style stereo compressor with threshold, ratio, attack, release, soft/hard knee, auto-makeup gain, dry/wet parallel mix, sidechain high-pass filter, and external sidechain bus support.
- [x] **RT-Safety**: Zero allocations/locks on the audio thread, parameter smoothing, full state save/restore.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Compressor topology modes**: Should the example ship a single clean VCA mode or include switchable VCA / Optical / FET detector curves?

➡️ Ship a clean VCA mode plus a selectable Optical soft-knee mode so the preset bar and selector attachment are both demonstrated without bloating the example.

---

❓ **Q2** - **Feedback**: Should the optical style be the one that measures its own output, instead of a separate feedback switch?

➡️ Yes. Optical compressors work that way, and one control stays easy to understand.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T19:33:43Z · @issuectl

Measured: static curve within 0.3 dB of theory for the clean style, same output at every block size, no memory use, state kept with random settings. Passes clap-validator and pluginval 10 on Windows and Linux. Not tried in a real DAW.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._

## Comments

### 2026-12-29T02:33:10Z · @claude

Correction: this was marked as run in a DAW, but it only ran in the format validators and in SYRUP's own test hosts. A run in a real DAW is still open.
