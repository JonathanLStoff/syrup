---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: dsp-engine-convolution
labels: [dsp]
parent: spatial-audio-advanced-dsp
blocked_by: ['@dsp-filters']
closed: 2026-12-28
---

# Add the zero-delay state-variable and ladder filters

**TLDR:** Analog-style filters that stay stable when moved fast.

## Scope

Part of `spatial-audio-advanced-dsp`, which holds the full goal and references.

- [x] `StateVariableTPTFilter` with LP, HP, BP and notch outputs
- [x] `LadderFilter` with drive
- [x] Stable under fast modulation

## Design questions

❓ **Q1** - **Ladder accuracy**: Should the ladder use one nonlinearity per stage with a fixed number of solver steps, so CPU cost never varies?

➡️ Yes. It sounds close to the analog circuit and has a predictable worst case.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped StateVariableFilter and LadderFilter. Both stay bounded with a random cutoff on every sample.
