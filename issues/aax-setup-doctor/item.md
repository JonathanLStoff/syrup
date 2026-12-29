---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [infra]
parent: aax-eden-fast-track
blocked_by: ['@aax-bridge-build']
---

# Add cargo syrup aax-setup and aax-doctor

**TLDR:** A command that checks your AAX setup and tells you how to fix it.

## Scope

Part of `aax-eden-fast-track`, which holds the full goal and references.

- [x] Check SDK path and version, long Windows paths, `wraptool`, signing certificates and Pro Tools plugin folders
- [x] Print exact fixes and write a gitignored config template

## Facts

- `wraptool` v5 is under `Program Files (x86)` on Windows, while v6 is expected under `Program Files`.

## Design questions

❓ **Q1** - **Changing the system**: Should `aax-setup` write only SYRUP's local config, and print the steps for anything outside the project?

➡️ Yes. SDK downloads and iLok changes need your own accounts.

---

❓ **Q2** - **Where settings live**: Where does `aax-setup` write its settings?

➡️ `.cargo/config.toml`, which it adds to `.gitignore`. It never overwrites an existing file.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
