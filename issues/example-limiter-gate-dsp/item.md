---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-limiter-gate
blocked_by: ['@example-workspace-scaffold', '@dsp-dynamics-delay', '@dsp-oversampling']
---

# Build the True-Peak Limiter & Noise Gate audio engine

**TLDR:** The sound part of the True-Peak Limiter & Noise Gate example plugin.

## Scope

Part of `example-limiter-gate`, which holds the full goal and references.

- [x] **DSP**: 4x oversampled true-peak brickwall limiter with lookahead (reporting latency accurately to the host) paired with a hysteresis noise gate/expander (threshold, range, attack, hold, release).
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Default lookahead latency**: Should lookahead default to `2.0 ms` (with a zero-latency mode toggle for live tracking) and dynamically report sample latency to the DAW host?

➡️ Yes — default to `2.0 ms` lookahead with a zero-latency live toggle that updates host latency reporting cleanly.

---

❓ **Q2** - **Order**: Should the gate run before the limiter?

➡️ Yes. The limiter must be last to guarantee the ceiling.

---

❓ **Q3** - **True peak in live mode**: The live mode has no delay, so it can only limit sample values, not the level between samples. Is that acceptable?

➡️ Yes. True-peak limiting needs lookahead, and the switch is named "No latency".

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T22:48:45Z · @issuectl

True-peak limiter with 2 ms lookahead, no-latency switch and hysteresis gate. True peak stays within 0.05 dB of the ceiling on tones. Checks: clap-validator, pluginval level 10 and the AAX validator pass, no memory use while processing, the same sound at every block size. Not tried in a real DAW.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._

## Comments

### 2026-12-29T02:33:10Z · @claude

Correction: this was marked as run in a DAW, but it only ran in the format validators and in SYRUP's own test hosts. A run in a real DAW is still open.
