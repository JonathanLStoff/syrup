---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [core]
parent: security-hardening-sbom-pluginval
blocked_by: ['@core-archives']
closed: 2026-12-28
---

# Add Zip64 and safe archive extraction

**TLDR:** Large zip files, and protection from malicious ones.

## Scope

Part of `security-hardening-sbom-pluginval`, which holds the full goal and references.

- [x] Zip64 read and write
- [x] Symlink and path-traversal confinement
- [x] Decompressed-size limits

## Design questions

❓ **Q1** - **Unsafe entries**: Should extraction stop with an error at the first entry that escapes the target folder, instead of skipping it?

➡️ Yes. Such an archive is broken or hostile, and a partial result hides that.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:18:17Z · @issuectl

Shipped extraction that refuses escaping names, links and oversized contents before writing. Zip64 headers are always written; no file above 4 GB was tried.
