---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [core]
parent: security-hardening-sbom-pluginval
blocked_by: ['@core-json-xml', '@value-tree', '@osc-messaging', '@wav-aiff-formats']
closed: 2026-12-28
---

# Bound every parser that reads untrusted data

**TLDR:** Limits that stop bad files from crashing a plugin.

## Scope

Part of `security-hardening-sbom-pluginval`, which holds the full goal and references.

- [x] XML entity-expansion limits
- [x] Malformed `ValueTree` and OSC packet validation
- [x] Malformed WAV, AIFF, FLAC, MP3, Vorbis and Opus handling

## Design questions

❓ **Q1** - **Limit defaults**: Should parsers ship with safe default limits that callers can raise, instead of no limits unless set?

➡️ Yes. The safe case should need no setup.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T18:53:41Z · @issuectl

All parsers have default limits. Hundreds of thousands to millions of damaged inputs for each of 22 formats gave no panic or hang. It found and fixed one crash: a CAF file could ask for 4 GB. The same check belongs upstream in symphonia.
