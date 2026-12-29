---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-process-context']
---

# Wrap atome's built-in effects for syrup-dsp

**TLDR:** Lets SYRUP plugins use the effects atome already has.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] Every `atome` effect usable in a `ProcessorChain`, with its parameters

## Facts

- The epic says 14 effects. `atome` 0.8.21 `src/plugins/atome.rs` has 17: gain, pan, width, filter, EQ, compressor, limiter, gate, saturation, tremolo, delay, chorus, flanger, reverb, polarity, phaser and de-esser.

## Design questions

❓ **Q1** - **Effect count**: Should all 17 current effects be wrapped, and the "14" in the docs be corrected?

➡️ Yes. The docs were written against an older `atome`.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T07:15:19Z · @claude

Not started: atome has to change first. Effect::set is the only way to change a parameter of a built-in effect (atome 0.8.25, src/plugins/atome.rs), and it builds the effect's whole schema with its strings on every call. That allocates, so a Processor cannot follow automation on the audio thread. Needed in atome: a way to set a parameter by number without allocating, for example Effect::set_number(index, f32) in the parameters! macro. The wrapper is small after that.

### 2026-12-29T14:32:41Z · @claude

atome 0.8.26 has Effect::set_number(index, f32), and its effects no longer allocate after the first block. It is committed on the local branch rel-0.8.26 and waits for the owner's push, which publishes it. Then SYRUP can require 0.8.26 and wrap the effects.

### 2026-12-29T15:52:07Z · @claude

syrup_dsp::effects::Effect wraps all 17 effects behind the feature effects (syrup feature effects). Parameters are set by number. SYRUP now requires atome 0.8.26 from crates.io. Tested: bit-identical with atome for 1, 2 and 6 channels, two sample rates and three settings each; the same sound after reset, with a separate input and with odd block sizes; no allocation while processing or setting; all 17 in a chain use 1.2% of one core. Values jump: atome does not smooth them. Not listened to.
