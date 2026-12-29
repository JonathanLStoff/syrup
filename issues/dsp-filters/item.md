---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-process-context']
closed: 2026-12-28
---

# Add IIR and FIR filters

**TLDR:** Standard audio filters.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] IIR biquads and coefficient design, FIR with debug checks
- [x] Smooth coefficient changes while running
- [x] State-variable and ladder filters are in `tpt-ladder-utilities`

## Design questions

❓ **Q1** - **Biquad form**: Should biquads use transposed direct form II with `f64` state, even when audio is `f32`?

➡️ Yes. Low-frequency filters at high sample rates are inaccurate with `f32` state.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:44Z · @issuectl

Shipped Biquad with seven designs and 5 ms coefficient fades, and Fir with windowed low-pass design. Magnitudes measured against theory.
