---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: core-events-data
labels: [core, rt-safety]
blocked_by: ['@core-foundation']
---

# Build the syrup-events message loop

**TLDR:** Sends work to the interface thread safely.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [ ] Message loop that runs standalone or inside a DAW-owned loop
- [ ] `MessageManager` with `call_async` and `callSync`, `AsyncUpdater`, `ChangeBroadcaster`/`ChangeListener`, `ApplicationCommandInfo`
- [ ] `is_message_thread()` without a mutex
- [ ] Posting from the audio thread never locks or allocates

## Design questions

❓ **Q1** - **callSync deadlocks**: Should `callSync` return an error when called from the audio thread, and run inline when called from the message thread?

➡️ Yes. Both cases would otherwise block or deadlock the host.

---

❓ **Q2** - **Audio thread requests**: Should requests from the audio thread wait up to about 15 milliseconds for the next check, instead of waking the interface at once?

➡️ Yes. Waking another thread is a system call, which the audio thread must avoid.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T07:21:51Z · @claude

Works on Windows: order, waiting, shutdown and audio-thread triggers checked. The Apple code compiles but has not run. Plugin wrappers do not call attach yet, and Linux hosts need them to call pump.

### 2026-12-28T14:36:18Z · @claude

Plugin windows now attach the loop when they open. On Linux they use the host's timer, through CLAP timer-support and VST3 IRunLoop. CLAP was run on Ubuntu; VST3 was not.
