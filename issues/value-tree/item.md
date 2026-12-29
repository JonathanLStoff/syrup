---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [core]
blocked_by: ['@core-json-xml', '@message-loop']
closed: 2026-12-28
---

# Build the reactive ValueTree

**TLDR:** Holds app data and reports each change.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [x] Hierarchical nodes, typed properties, listeners
- [x] Binary, XML and JSON serialization
- [x] Atomic snapshots for the audio thread

## Design questions

❓ **Q1** - **`ValueTree` thread-safety contract**: Should `ValueTree` enforce message-thread ownership with lock-free atomic mirrors for audio-thread parameter snapshots (preventing mutexes on the audio thread), or use interior `RwLock` sharing?

➡️ Enforce message-thread mutation on `ValueTree` with lock-free atomic/ring-buffer snapshots for the audio thread so the RT callback never locks.

---

❓ **Q2** - **Binary format stability**: Should the binary format carry a version number and stay readable by every later SYRUP release?

➡️ Yes. DAW projects store this data for years.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Resolution

### 2026-12-28T07:18:18Z · @issuectl

Shipped Tree, TreeData and Mirror in syrup-data-structures, with versioned binary, JSON and XML forms. Tree cannot leave its thread, which the compiler enforces.
