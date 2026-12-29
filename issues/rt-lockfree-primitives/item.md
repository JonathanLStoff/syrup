---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [rt-safety, core]
parent: rt-safety-guards-lockfree
blocked_by: ['@core-foundation']
closed: 2026-12-28
---

# Add lock-free queues, triple buffers and RT pools

**TLDR:** Passes data between threads without locks.

## Scope

Part of `rt-safety-guards-lockfree`, which holds the full goal and references.

- [x] Bounded SPSC, MPSC and MPMC queues
- [x] Variable-size audio-to-UI ring buffer, `TripleBuffer<T>`, `FixedSizeFunction`
- [x] Pre-allocated arena and slab pools

## Facts

- `atome` already depends on `ringbuf` 0.5 and `atomic-queue` 2.2.

## Design questions

❓ **Q1** - **Existing queue crates**: Should the queues wrap `ringbuf` and `atomic-queue`, writing new code only for the triple buffer, `FixedSizeFunction` and pools?

➡️ Yes. Those two are already in the dependency tree, and new lock-free code is hard to get right.

---

❓ **Q2** - **Full queue behavior**: When a queue is full, should a push return the value to the caller as an error instead of overwriting old data?

➡️ Yes. Dropped events should be visible. Telemetry uses the triple buffer, where the latest value wins.

---

❓ **Q3** - **ringbuf version**: Should SYRUP stay on `ringbuf` 0.4 instead of the newer 0.5?

➡️ Yes. Version 0.5 does not build on Rust 1.85, the oldest version you accepted.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T06:44:43Z · @claude

Uses crossbeam-queue instead of atomic-queue for the multi-producer queues. atomic-queue 2.2 drops the item when full, which breaks the accepted answer that a full queue returns it and could free memory on the audio thread.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped spsc with bulk push, SharedQueue for several producers and consumers, triple_buffer, FixedSizeFunction, Pool and Scratch. SharedQueue uses crossbeam-queue because atomic-queue loses the item when full.
