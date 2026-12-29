---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: gui-widgets-animation
labels: [gui, dsp]
parent: declarative-ui-inspector-profiler
blocked_by: ['@basic-widgets', '@fft-backends', '@rt-lockfree-primitives', '@audio-format-traits']
closed: 2026-12-28
---

# Add native meters, scopes, spectrum and waveform views

**TLDR:** Native meters, scopes and spectrum displays.

## Scope

Part of `declarative-ui-inspector-profiler`, which holds the full goal and references.

- [x] Peak, RMS, LUFS and gain-reduction meters
- [x] Oscilloscope, spectrum analyzer, EQ curve
- [x] `AudioThumbnail` and `AudioThumbnailCache` rendered in the background

## Design questions

❓ **Q1** - **Where analysis runs**: Should the audio thread only copy samples, with FFT and loudness work done on the UI side?

➡️ Yes. The audio thread's cost stays small and constant.

---

❓ **Q2** - **Loudness standard**: Should the loudness meter follow ITU-R BS.1770 and EBU R 128, with true peak?

➡️ Yes. Broadcasters and streaming services use them.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T22:16:01Z · @issuectl

Meter (peak, reduction; RMS and LUFS through syrup-dsp), Scope, SpectrumView with response curve, WaveformView, Thumbnail and ThumbnailCache. LoudnessMeter matches the EBU Tech 3341/3342 cases that were tried.
