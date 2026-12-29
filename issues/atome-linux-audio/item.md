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

# Complete the ALSA and JACK backends in atome

**TLDR:** Sound input and output on Linux, in atome.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [ ] ALSA by default, JACK as an opt-in feature
- [ ] Works through PipeWire's ALSA and JACK layers

## Design questions

❓ **Q1** - **Native PipeWire**: Should a native PipeWire backend stay out of scope, relying on its ALSA and JACK compatibility?

➡️ Yes. The compatibility layers cover current distros, and the scope names only ALSA and JACK.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
