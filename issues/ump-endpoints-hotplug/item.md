---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: audio-devices-midi
labels: [midi]
parent: midi2-ump-plugins-ci
blocked_by: ['@midi-device-io', '@midi-event-buffer']
---

# Add UMP endpoints, sessions and hot-plug events

## Scope

Part of `midi2-ump-plugins-ci`, which holds the full goal and references.

- [ ] UMP endpoints and sessions on CoreMIDI and ALSA, with MIDI 1.0 fallback on WinMM and WinRT
- [ ] `DisconnectionListener` on every backend

## Design questions

None: endpoint behavior follows the OS APIs, and the fallback rule is the lossless translation in `midi-messages`.
