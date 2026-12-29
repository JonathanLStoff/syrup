---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: plugin-format-wrappers
labels: [au]
blocked_by: ['@export-macro-descriptor', '@clap-export', '@standalone-runner']
---

# Export plugins as AUv3 app extensions

**TLDR:** Builds Audio Unit v3 plugins for macOS and iOS.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [ ] `.appex` for macOS and iOS, inside a container app

## Facts

- Needs a Mac with Xcode, and an Apple Developer account to run on a device.

## Design questions

❓ **Q1** - **Container app**: Should the container app be SYRUP's Standalone build of the same plugin?

➡️ Yes. Apple requires a container app, and the Standalone is already useful by itself.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
