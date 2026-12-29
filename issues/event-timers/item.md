---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [core]
blocked_by: ['@message-loop']
closed: 2026-12-28
---

# Add message-thread and high-resolution timers

**TLDR:** Repeating timers for interfaces and precise background work.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [x] Coalesced message-thread `Timer`
- [x] `HighResolutionTimer` on its own thread

## Design questions

❓ **Q1** - **Shared timer thread**: Should all high-resolution timers in a process share one thread, with a dedicated thread as an option?

➡️ Yes. A session with many plugin instances should not create a thread for each one.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:21:51Z · @issuectl

Shipped Timer and HighResolutionTimer in syrup-events. A 5 ms timer measured 5.04 ms median and 5.70 ms worst on Windows.
