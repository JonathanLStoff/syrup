---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: audio-devices-midi
labels: [dsp, rt-safety]
blocked_by: ['@workspace-crate-layout']
closed: 2026-12-28
---

# Build AudioBuffer and AudioChannelSet

**TLDR:** The basic containers that hold audio.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] Generic `AudioBuffer` and borrowed views
- [x] `AudioChannelSet` for mono and stereo; surround and Ambisonics are in `surround-channel-sets`
- [x] `FloatVectorOperations` for `f32` and `ScopedNoDenormals`

## Facts

- `atome` works with interleaved samples and generic types from `i8` to `f64`.

## Design questions

❓ **Q1** - **Buffer layout**: Should `AudioBuffer` store channels separately (planar), converting to interleaved only at the `atome` boundary?

➡️ Yes. Plugin formats pass separate channel pointers, so processing needs no copy.

---

❓ **Q2** - **Sample types**: Should `AudioBuffer` support `f32` and `f64` only, leaving integer formats to file and device code?

➡️ Yes. No plugin format processes integer audio.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:44Z · @issuectl

Shipped AudioBuffer, borrowed views, channel sets, vector operations and ScopedNoDenormals in syrup-audio-basics and syrup-dsp-simd. Checked on Windows x64; the ARM code is not run yet.
