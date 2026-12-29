---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: audio-devices-midi
labels: [midi]
blocked_by: ['@workspace-crate-layout']
closed: 2026-12-28
---

# Add MIDI 1.0 messages and UMP types

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] MIDI 1.0 message types and parsing, running status, SysEx
- [x] UMP words and lossless MIDI 1.0 translation

## Design questions

None: message layouts and translation rules come from the MIDI 1.0 and MIDI 2.0 specifications.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped MidiMessage, StreamParser and Ump. MIDI 1.0 to UMP and back through MIDI 2.0 is lossless for every channel message.
