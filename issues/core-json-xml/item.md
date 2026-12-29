---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [core]
blocked_by: ['@core-foundation']
closed: 2026-12-28
---

# Parse and write JSON and XML in syrup-core

**TLDR:** Reads and writes JSON and XML.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [x] JSON and XML parsing and serialization used by state, presets and manifests
- [x] Depth and size limits passed in by the caller

## Design questions

❓ **Q1** - **Parser crates**: Should this use `serde_json` for JSON and `quick-xml` for XML instead of in-house parsers?

➡️ Yes. ADR-0001 allows permissively licensed crates behind SYRUP APIs, and mature parsers are safer.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:18:17Z · @issuectl

Shipped JSON and XML with size and depth limits. Entities a document defines itself are refused.
