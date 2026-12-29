---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: audio-devices-midi
labels: [midi]
parent: midi2-ump-plugins-ci
blocked_by: ['@midi-event-buffer', '@core-json-xml']
---

# Implement MIDI-CI in syrup-midi-ci

**TLDR:** MIDI 2.0 devices discovering each other's abilities.

## Scope

Part of `midi2-ump-plugins-ci`, which holds the full goal and references.

- [ ] Discovery with MUIDs
- [ ] Profile Configuration (`ProfileDelegate`), Property Exchange (`PropertyDelegate`), Process Inquiry

## Design questions

❓ **Q1** - **Roles**: Should SYRUP implement both sides, initiator and responder, for all four parts?

➡️ Yes. Hosts need one side and plugins the other, and testing one needs its counterpart.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
