---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-phaser
blocked_by: ['@example-workspace-scaffold', '@dsp-oscillators-phaser']
---

# Build the Multi-Stage All-Pass Phaser audio engine

**TLDR:** The sound part of the Multi-Stage All-Pass Phaser example plugin.

## Scope

Part of `example-phaser`, which holds the full goal and references.

- [x] **DSP**: Uses `syrup-dsp`'s `Phaser` building block extended with selectable 4/6/8/12-stage all-pass cascades, center frequency, sweep range, LFO rate/waveform/stereo phase offset, feedback polarity, and dry/wet mix.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **LFO waveform set**: Should the phaser LFO support Sine, Triangle, Sample-and-Hold, and Barberpole (endless sweep) modes?

➡️ Yes — support Sine, Triangle, and Sample-and-Hold in v1 (keeping Barberpole optional if extra all-pass stages are added later).

---

❓ **Q2** - **Changing stages**: Should the effect fade out and in for 10 ms when the number of stages changes?

➡️ Yes. It avoids a click.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T22:48:45Z · @issuectl

Phaser with 4, 6, 8 or 12 stages and three sweeps. The displayed response matches the measured one within 0.001 dB. Checks: clap-validator, pluginval level 10 and the AAX validator pass, no memory use while processing, the same sound at every block size. Not tried in a real DAW.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._

## Comments

### 2026-12-29T02:33:11Z · @claude

Correction: this was marked as run in a DAW, but it only ran in the format validators and in SYRUP's own test hosts. A run in a real DAW is still open.
