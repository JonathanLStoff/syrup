---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: audio-devices-midi
labels: [midi]
blocked_by: ['@midi-device-io', '@ump-endpoints-hotplug']
---

# Support Windows MIDI Services 2.0

**TLDR:** The new Windows MIDI 2.0 system.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [ ] Opt-in backend for Windows SDK 10.0.20348.0+
- [ ] Runtime detection

## Design questions

❓ **Q1** - **Windows MIDI Services 2.0 packaging**: Since Windows MIDI Services requires Windows SDK `10.0.20348.0+` and runtime package presence, should it be feature-gated (`windows-midi-services`) with graceful runtime fallback to WinRT/WinMM when absent?

➡️ Yes — opt-in `windows-midi-services` feature with automatic runtime fallback to WinRT BLE or WinMM on older Windows builds.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
