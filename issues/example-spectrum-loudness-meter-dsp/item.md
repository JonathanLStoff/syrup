---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-spectrum-loudness-meter
blocked_by: ['@example-workspace-scaffold', '@fft-backends', '@dsp-filters', '@dsp-oversampling']
---

# Build the Spectrum Analyzer & LUFS Loudness Meter audio engine

**TLDR:** The sound part of the Spectrum Analyzer & LUFS Loudness Meter example plugin.

## Scope

Part of `example-spectrum-loudness-meter`, which holds the full goal and references.

- [x] **DSP / Metering**: ITU-R BS.1770-4 / EBU R128 loudness metering (Momentary, Short-Term, Integrated LUFS, Loudness Range LRA), 4x oversampled True-Peak (dBTP), stereo phase correlation & goniometer/vectorscope, real-time multi-resolution FFT spectrum analyzer, and basic utility controls (gain, phase invert, L/R swap, mono sum, M/S audition).
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Integration reset behavior**: Should Integrated LUFS automatically reset on DAW transport start (with a manual Reset button and hold toggle)?

➡️ Yes — provide a manual Reset button plus an opt-in "Reset on Transport Start" toggle enabled by default.

---

❓ **Q2** - **Audio path**: Should audio pass through bit-exact when no utility control is active?

➡️ Yes. A meter must not change the signal.

---

❓ **Q3** - **Where to measure**: Should loudness be measured on the audio thread, so that it keeps counting while the window is closed?

➡️ Yes. The meter uses no memory after it is made, so this is safe.

---

❓ **Q4** - **Hold**: Should Hold pause the loudness numbers while the spectrum and the stereo display keep moving?

➡️ Yes.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T23:04:58Z · @issuectl

Loudness, true peak, correlation, goniometer and a spectrum with three resolutions, plus gain, invert, swap, mono and side. Sound is bit-exact while no tool is in use. clap-validator, pluginval level 10 and the AAX validator pass. Not tried in a real DAW.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._

## Comments

### 2026-12-29T02:33:13Z · @claude

Correction: this was marked as run in a DAW, but it only ran in the format validators and in SYRUP's own test hosts. A run in a real DAW is still open.
