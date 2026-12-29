---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: audio-devices-midi
labels: [rt-safety, dsp]
blocked_by: ['@audio-device-manager', '@sample-interpolators']
---

# Add duplex I/O with clock drift correction to atome

**TLDR:** Records and plays on different devices without drifting apart, in atome.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] Combined input and output across different devices
- [x] Adaptive resampling to correct drift

## Design questions

❓ **Q1** - **When to resample**: Should drift correction run only when input and output use different clocks?

➡️ Yes. A single interface needs no resampling and keeps bit-exact audio.

---

❓ **Q2** - **Drift correction in SYRUP first**: Should SYRUP keep its own working drift correction until `atome` has the same, because every `atome` release is final?

➡️ Yes. Apps work today, and the code can move without a change for users.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T18:26:10Z · @claude

SYRUP has working drift correction in crates/syrup-audio-devices/src/bridge.rs. This ticket stays open for moving it into atome.
