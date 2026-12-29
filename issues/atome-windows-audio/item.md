---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: audio-devices-midi
labels: [rt-safety]
blocked_by: ['@audio-device-manager']
---

# Complete the Windows audio backends in atome

**TLDR:** Sound input and output on Windows, in atome.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [ ] WASAPI shared, exclusive and low-latency shared modes
- [ ] `legacy-directsound`
- [ ] ASIO through the existing `atome` `asio` feature

## Facts

- `atome`'s ASIO build needs the ASIO SDK and LLVM/Clang on `PATH`.

## Design questions

❓ **Q1** - **Default Windows mode**: Should WASAPI low-latency shared mode be the default, falling back to normal shared mode when a driver refuses it?

➡️ Yes. Latency is lower without locking other apps out of the device.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
