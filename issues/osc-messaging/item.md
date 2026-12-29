---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: audio-devices-midi
labels: [midi]
blocked_by: ['@core-foundation']
closed: 2026-12-28
---

# Add OSC over UDP and TCP

**TLDR:** OSC control messages over the network.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] Messages, bundles, address patterns, sender and receiver

## Design questions

❓ **Q1** - **OSC crate**: Should `syrup-osc` use the `rosc` crate for encoding and decoding, and add only transport and dispatch?

➡️ Yes. The wire format is fixed, so a second encoder adds nothing.

---

❓ **Q2** - **TCP framing**: Should OSC over TCP put the length in front of each packet (OSC 1.0) instead of using SLIP (OSC 1.1)?

➡️ Yes. It is the most widely supported form, and SLIP can be added when someone needs it.

---

❓ **Q3** - **Address matching**: Should SYRUP match address patterns itself instead of using the matcher in rosc?

➡️ Yes. The one in rosc does not let `*` match nothing, and lets `[a-c]` match several characters.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:54:24Z · @issuectl

Shipped syrup-osc. UDP and TCP round trips worked, and deeply nested and 300,000 damaged packets were handled without a crash.
