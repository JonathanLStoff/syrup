---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: dsp-engine-convolution
labels: [dsp, rt-safety]
blocked_by: ['@fft-backends', '@rt-lockfree-primitives', '@audio-format-traits']
closed: 2026-12-28
---

# Build the wait-free partitioned convolution engine

**TLDR:** Convolution reverb that is safe in real time.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] Fixed-latency and non-uniform partitioning
- [x] `loadImpulseResponse()` from file, memory or `AudioBuffer`; mono/stereo, trimming, normalization

## Design questions

❓ **Q1** - **Background IR preparation for `Convolution::loadImpulseResponse`**: Should impulse-response resampling/partitioning run on a dedicated background worker pool owned by `Convolution` (swapping prepared partitions via an atomic pointer/epoch queue), or require the caller to pass an executor?

➡️ Own a lightweight lazy background worker thread (with an optional caller-supplied executor override) so `loadImpulseResponse()` is wait-free out of the box.

---

❓ **Q2** - **Swapping responses**: Should a new impulse response crossfade in over a short time (default 50 ms) instead of switching at once?

➡️ Yes. An instant switch clicks.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Comments

### 2026-12-28T07:18:18Z · @claude

Convolution matches direct computation to about -130 dB. Loading from a file waits for wav-aiff-formats.

## Resolution

### 2026-12-28T18:37:17Z · @issuectl

Convolution with zero or fixed latency, growing partitions, crossfaded loading from a buffer, file or memory (syrup-audio-utils load_impulse and read_impulse).
