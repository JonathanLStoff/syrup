---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-process-context']
---

# Wrap atome's built-in effects for syrup-dsp

**TLDR:** Lets SYRUP plugins use the effects atome already has.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [ ] Every `atome` effect usable in a `ProcessorChain`, with its parameters

## Facts

- The epic says 14 effects. `atome` 0.8.21 `src/plugins/atome.rs` has 17: gain, pan, width, filter, EQ, compressor, limiter, gate, saturation, tremolo, delay, chorus, flanger, reverb, polarity, phaser and de-esser.

## Design questions

❓ **Q1** - **Effect count**: Should all 17 current effects be wrapped, and the "14" in the docs be corrected?

➡️ Yes. The docs were written against an older `atome`.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
