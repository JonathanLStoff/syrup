---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-filters', '@sample-interpolators']
closed: 2026-12-28
---

# Add dynamics processors and delay lines

**TLDR:** Compressor, limiter, gate, expander and delay.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] Compressor, limiter, gate and expander blocks
- [x] `DelayLine` with selectable interpolation
- [x] `BallisticsFilter`, `DryWetMixer`, `ADSR` and `SmoothedValue`

## Facts

- These helpers are listed under both the DSP epic and `spatial-audio-advanced-dsp`. They are tracked only here.

## Design questions

❓ **Q1** - **Stereo linking**: Should dynamics processors link channels by default, with an adjustable link amount?

➡️ Yes. Unlinked compression moves the stereo image.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped Compressor, Limiter, Gate, Expander, DelayLine, Ballistics, DryWetMixer, Adsr and SmoothedValue.
