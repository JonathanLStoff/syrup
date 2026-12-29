---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: audio-devices-midi
labels: [midi]
blocked_by: ['@midi-messages', '@message-loop']
---

# Add MIDI device input and output on every platform

**TLDR:** MIDI input and output on every platform.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [ ] CoreMIDI, WinMM, WinRT MIDI with BLE (Windows 10 1809+), ALSA, iOS and Android
- [x] Virtual ports where the OS supports them

## Design questions

❓ **Q1** - **MIDI backend**: Should this extend the `midir` crate for basic ports and add direct OS calls only for BLE, UMP and hot-plug?

➡️ Yes. The common paths are already covered there.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T18:26:10Z · @claude

Ports are listed and opened on Windows. Left: play a real keyboard, hot-plug, macOS and Linux runs, BLE pairing. The winrt-midi feature uses WinRT, which shows paired BLE devices.
