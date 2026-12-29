---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: processors-and-hosting
labels: [host]
blocked_by: ['@plugin-format-manager', '@plugin-ara-hooks']
---

# Host ARA plugins

**TLDR:** Hosts plugins that use ARA, such as pitch editors.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [ ] `host-ara` behind an external SDK path
- [ ] Document controllers, regions and playback renderers

## Design questions

❓ **Q1** - **Which companion formats**: Should ARA hosting start with VST3 only and add CLAP and AU later?

➡️ Yes. Most ARA plugins ship as VST3.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
