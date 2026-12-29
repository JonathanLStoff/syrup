---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [core]
blocked_by: ['@workspace-crate-layout']
closed: 2026-12-28
---

# Build syrup-core files, threads, logging and diagnostics

**TLDR:** Files, threads, logging and other basics.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [x] String helpers, containers and `Range` types
- [x] File and directory I/O, standard per-OS locations
- [x] Threads and priorities, leak diagnostics, machine ID, structured logging

## Design questions

❓ **Q1** - **Standard library first**: Should `syrup-core` re-use `std` types (`String`, `Vec`, `Path`, `std::thread`) and add only what `std` lacks, instead of wrapping them in SYRUP types?

➡️ Yes. There is less code to maintain, and it works with every other Rust crate.

---

❓ **Q2** - **Machine ID privacy**: Should the machine ID be exposed only as a salted hash, with a per-product salt?

➡️ Yes. Licensing still works, and the raw hardware identifier never leaves the machine.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Resolution

### 2026-12-28T07:18:17Z · @issuectl

Shipped text helpers, RangeSet, folders, atomic files, thread priorities, leak counts, salted machine id and file logging in syrup-core. Android has no machine id without its Java API.
