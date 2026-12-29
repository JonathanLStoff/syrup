---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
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

- [ ] Polyphonic phase-vocoder engine with reported latency
- [ ] No allocation while running

## Design questions

❓ **Q1** - **Pitch/time-stretching licensing & implementation**: Should SYRUP implement its real-time polyphonic pitch/time-stretcher in pure Rust inside `syrup-dsp` (clean `MITNC-1.0`, zero C++ deps, works on WASM + all 5 OSes)?

➡️ Yes — pure Rust inside `syrup-dsp` so it compiles identically across Windows, macOS, Linux, iOS, Android, and WASM with zero C++ toolchain friction.

---

❓ **Q2** - **Quality target**: Should quality be accepted by the owner's listening test against Signalsmith Stretch on a fixed set of clips?

➡️ Yes. No single measurement captures stretch quality.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
