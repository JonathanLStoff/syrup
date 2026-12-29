---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: processors-and-hosting
labels: [host, vst3, au, clap]
parent: preset-manager-interop
blocked_by: ['@preset-manager-core']
---

# Read and write host preset files

**TLDR:** Reads and writes the preset files hosts use.

## Scope

Part of `preset-manager-interop`, which holds the full goal and references.

- [ ] `.vstpreset`, `.aupreset` and CLAP preset discovery

## Facts

- CLAP has a preset-discovery extension, not a standard preset file. `.clap-preset` would be a SYRUP-defined file.

## Design questions

❓ **Q1** - **CLAP presets**: Should CLAP preset discovery index the native `.syruppreset` files, dropping a separate `.clap-preset` format?

➡️ Yes. Hosts see the same presets with one less file type.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
