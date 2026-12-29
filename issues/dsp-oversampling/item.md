---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-filters']
closed: 2026-12-28
---

# Add 2x to 16x oversampling

**TLDR:** Runs effects at a higher rate to avoid harsh artifacts.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] Polyphase IIR and FIR half-band stages
- [x] Latency reported in samples

## Design questions

❓ **Q1** - **Default filter**: Should FIR (linear phase) be the default, with IIR as the low-latency choice?

➡️ Yes. It keeps the phase intact for dry/wet mixing.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped Oversampled at 2x to 16x with linear-phase and low-latency filters and exact sample latency. Audible aliasing of a driven tanh is below -110 dB from 4x.
