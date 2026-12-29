---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: dsp-engine-convolution
labels: [dsp, rt-safety]
parent: spatial-audio-advanced-dsp
blocked_by: ['@fft-backends']
---

# Build real-time pitch shifting and time stretching

**TLDR:** Changes pitch or speed independently.

## Scope

Part of `spatial-audio-advanced-dsp`, which holds the full goal and references.

- [x] Polyphonic phase-vocoder engine with reported latency
- [x] No allocation while running

## Design questions

❓ **Q1** - **Pitch/time-stretching licensing & implementation**: Should SYRUP implement its real-time polyphonic pitch/time-stretcher in pure Rust inside `syrup-dsp` (clean `MITNC-1.0`, zero C++ deps, works on WASM + all 5 OSes)?

➡️ Yes — pure Rust inside `syrup-dsp` so it compiles identically across Windows, macOS, Linux, iOS, Android, and WASM with zero C++ toolchain friction.

---

❓ **Q2** - **Quality target**: Should quality be accepted by the owner's listening test against Signalsmith Stretch on a fixed set of clips?

➡️ Yes. No single measurement captures stretch quality.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

- 2026-12-29, by the owner: the setting is a speed. 1.5 is faster and 0.75 is slower.

## Comments

### 2026-12-29T07:14:59Z · @claude

Stretcher (real time, any ratio of input to output) and stretch (whole sounds) in syrup-dsp. Measured at 48 kHz: tones from 82 Hz to 3.5 kHz at six pitches and five lengths stay within 0.001 cents and 0.2 dB, with other sound below -77 dB; stereo phase and balance are kept; noise passes unchanged at ratio 1 (3.7e-5); drum hits start within 5 ms with at most 1.3% of their energy early; blocks of 1 to 5000 frames give identical output; no allocations; 1.5% of real time in stereo. Delay 4096 samples (85 ms). A low chord (110 and 139 Hz together) made 1.5 times longer is rough with the default window (-22 dB) and clean with a window of 170 ms (-56 dB). Open: the owner's listening test against Signalsmith Stretch (Q2), voices and full mixes.

### 2026-12-29T14:32:41Z · @claude

StretchSettings.length became StretchSettings.speed. All earlier measurements pass again. The owner listened to speech at four settings on 2026-12-29 and said the sounds work; there was no comparison with Signalsmith Stretch, and full mixes are still open.
