---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-process-context']
closed: 2026-12-28
---

# Add oscillators, waveshaping and the phaser block

**TLDR:** Oscillators, wave shaping and phaser.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] Callback and wavetable `Oscillator`
- [x] `Waveshaper`
- [x] `Phaser` with LFO all-pass modulation

## Design questions

❓ **Q1** - **Band limiting**: Should the built-in saw, square and triangle be band-limited by default?

➡️ Yes. Aliasing-free shapes are what users expect, and the callback form still allows raw waves.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped Oscillator (band-limited shapes and callbacks), Wavetable, Waveshaper and Phaser.
