---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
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

- [x] Discovery with MUIDs
- [x] Profile Configuration (`ProfileDelegate`), Property Exchange (`PropertyDelegate`), Process Inquiry

## Design questions

❓ **Q1** - **Roles**: Should SYRUP implement both sides, initiator and responder, for all four parts?

➡️ Yes. Hosts need one side and plugins the other, and testing one needs its counterpart.

---

❓ **Q2** - **No ports of its own**: Should a device take and give messages and leave the MIDI ports, threads and clock to the caller?

➡️ Yes. The same code then works in a plugin, in an app and in a test.

---

❓ **Q3** - **Old protocol negotiation**: Should SYRUP leave out the messages that choose between MIDI 1.0 and 2.0, which MIDI-CI 1.2 dropped?

➡️ Yes. UMP endpoints choose the protocol now, in `ump-endpoints-hotplug`.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2 and Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T19:18:03Z · @claude

syrup-midi-ci is done (syrup feature midi-ci). The byte layouts were checked against two independent open implementations, AM_MIDI2.0Lib and ktmidi, not against the text of the standard. Tests: exact bytes of the main messages, two SYRUP devices that find each other, use profiles, properties in all three encodings, subscriptions, reports, time-outs, equal numbers and lost parts, and a reply to a version 1 device. 932,000 random conversations in one minute without a crash. Not checked: real MIDI 2.0 hardware or another program's MIDI-CI.
