---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
parent: spatial-audio-advanced-dsp
blocked_by: ['@sample-interpolators']
closed: 2026-12-28
---

# Add high-quality sample-rate conversion

**TLDR:** Converts audio between sample rates.

## Scope

Part of `spatial-audio-advanced-dsp`, which holds the full goal and references.

- [x] Polyphase sinc and variable-ratio resamplers
- [x] Quality presets with stated passband and stopband figures

## Design questions

❓ **Q1** - **Resampler crate**: Should this wrap the `rubato` crate, adding only presets and SYRUP buffer support?

➡️ Yes. It is pure Rust, real-time safe and covers both modes.

---

❓ **Q2** - **rubato version**: Should SYRUP use rubato 4 instead of 5?

➡️ Yes. Version 4 supports Rust 1.85, which is the oldest version SYRUP promises.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:54:24Z · @issuectl

Shipped SincResampler for running audio and resample() for recordings. Noise measured below -130 dB, and running audio allocates nothing.
