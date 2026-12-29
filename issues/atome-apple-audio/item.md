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

# Complete the CoreAudio backends in atome

**TLDR:** Sound input and output on macOS and iOS, in atome.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [ ] Low-latency aggregate devices and physical sub-device channel names
- [ ] iOS audio session handling and interruptions

## Facts

- Building and testing this needs a Mac. iOS also needs a device for latency checks.

## Design questions

❓ **Q1** - **iOS session owner**: Should SYRUP set up the iOS audio session only in Standalone apps, and never inside an AUv3 extension?

➡️ Yes. In an extension, the host app owns the session.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
