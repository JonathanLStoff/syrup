---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@crypto-primitives', '@core-http-client']
---

# Add license keys and online unlocking

**TLDR:** License keys and online unlocking.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [ ] `OnlineUnlockStatus`, signed keys, machine IDs, offline and online states

## Design questions

❓ **Q1** - **Server unreachable**: Should a plugin that was unlocked before keep working offline without a time limit?

➡️ Yes. Studio machines are often offline, and a session must open.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
