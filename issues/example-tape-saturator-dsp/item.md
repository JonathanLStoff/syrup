---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-tape-saturator
blocked_by: ['@example-workspace-scaffold', '@dsp-oversampling', '@dsp-filters']
---

# Build the Oversampled Tape & Tube Saturator audio engine

**TLDR:** The sound part of the Oversampled Tape & Tube Saturator example plugin.

## Scope

Part of `example-tape-saturator`, which holds the full goal and references.

- [x] **DSP**: Selectable Tape / Triode / Pentode saturation curves with asymmetric bias, pre/post emphasis tilt EQ, `syrup-dsp` `Oversampling` (1x/2x/4x/8x with host latency reporting), DC blocker, auto-gain compensation, and wet/dry mix.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Default oversampling factor**: Should the saturator default to `4x` oversampling (good aliasing suppression vs. CPU) with `1x`/`2x`/`8x` selectable?

➡️ Yes — default to `4x` oversampling with `1x`/`2x`/`8x` choices and dynamic host latency updates.

---

❓ **Q2** - **Auto gain**: Should automatic gain use a fixed curve per drive setting, not follow the signal?

➡️ Yes. It behaves the same every time and adds no pumping.

---

❓ **Q3** - **Level for auto gain**: Should automatic gain keep a -12 dBFS sine wave equally loud?

➡️ Yes. That is a usual level for a single track.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T19:42:46Z · @issuectl

Measured: aliases fall from -13 dB to about -70 dB at 4x, auto gain holds the level within 0.1 dB, latency is exact, no memory use. Passes clap-validator, pluginval 10 and the AAX validator. Not tried in a real DAW.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._

## Comments

### 2026-12-29T02:33:13Z · @claude

Correction: this was marked as run in a DAW, but it only ran in the format validators and in SYRUP's own test hosts. A run in a real DAW is still open.
