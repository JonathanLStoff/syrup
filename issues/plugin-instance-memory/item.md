---
created: 2026-12-29
updated: 2026-12-29
type: improvement
status: open
priority: normal
epic: core-events-data
labels: [rt-safety]
blocked_by: ['@memory-baseline']
---

# Use less memory for each plugin instance

**TLDR:** Large projects open many instances, so each one should be small.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [ ] Give event buffers only to plugins that use MIDI
- [ ] Choose smaller buffers that still never allocate on the audio thread
- [ ] Compare with the result of `memory-baseline`

## Facts

- `crates/syrup-audio-plugin-client/src/render.rs` gives every instance four event buffers of 4096 events with 20 bytes each. That is 328 KB, also for effects without MIDI. A buffer of 64 KB for system exclusive messages comes on top.
- The VST3 code adds a queue of 8192 events, and the Audio Unit code has its own buffers of 4096 events and 64 KB.

## Design questions

❓ **Q1** - **Plugins without MIDI**: Should a plugin that declares no MIDI get no event buffers at all?

➡️ Yes. Its host sends no events, so nothing is lost.

---

❓ **Q2** - **Smaller buffers**: Should plugins with MIDI keep room for 4096 events in each block?

➡️ Yes, until the measurement shows that it matters. Lost notes are worse than 80 KB.

## Decided

- 2026-12-29, Q1: yes. Q2 is still open.
