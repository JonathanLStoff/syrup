---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: plugin-format-wrappers
labels: [vst3]
blocked_by: ['@vst3-export', '@audiosuite-processing']
---

# Add ARA support to exported plugins

**TLDR:** Adds ARA support to exported plugins.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [ ] `format-ara` behind an external SDK path

## Design questions

❓ **Q1** - **ARA over which format**: Should ARA export start with VST3 only?

➡️ Yes. Most ARA hosts support it, and hosting starts there too.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
