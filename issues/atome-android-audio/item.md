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

# Complete the Oboe and OpenSL ES backends in atome

**TLDR:** Sound input and output on Android, in atome.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [ ] Oboe by default with an optional stabilized callback
- [ ] `legacy-opensles`

## Facts

- Oboe is a C++ library, so this backend needs the Android NDK C++ toolchain. Latency checks need a phone.

## Design questions

❓ **Q1** - **Oboe or AAudio**: Should this bind Oboe, even though it adds C++ to Android builds, instead of calling AAudio directly from Rust?

➡️ Yes. ADR-0002 names Oboe as the default, and it carries fixes for many device-specific bugs.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
