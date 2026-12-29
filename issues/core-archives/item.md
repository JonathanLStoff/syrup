---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: core-events-data
labels: [core]
blocked_by: ['@core-foundation']
closed: 2026-12-28
---

# Read and write zip and gzip archives in syrup-core

**TLDR:** Reads and writes zip and gzip files.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [x] Zip and gzip read/write over files and memory
- [x] Zip64 and extraction confinement are in `archive-hardening`

## Design questions

❓ **Q1** - **Archive crates**: Should this wrap the `zip` and `flate2` crates with the pure-Rust deflate backend?

➡️ Yes. No C toolchain is needed on any platform.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:18:17Z · @issuectl

Shipped zip and gzip reading and writing over files and memory.
