---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: core-events-data
labels: [core]
blocked_by: ['@value-tree']
closed: 2026-12-28
---

# Add UndoManager transactions over ValueTree

**TLDR:** Undo and redo.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [x] Undo/redo with grouping and coalescing
- [x] Bounded history

## Design questions

❓ **Q1** - **History limit**: Should history be limited by total size (default 30 MB) and always keep at least 30 transactions?

➡️ Yes. Large edits stay bounded, and small sessions never lose recent undo steps.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:18:18Z · @issuectl

Shipped UndoManager with named steps, merging and size limits. 300 random sessions undid and redid without a mismatch.
