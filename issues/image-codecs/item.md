---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@workspace-crate-layout']
---

# Decode and encode PNG, JPEG and GIF

**TLDR:** Reads and writes PNG, JPEG and GIF.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [ ] Headless codecs, usable in build scripts

## Facts

- `vtome` already uses the `image` 0.25 crate.

## Design questions

❓ **Q1** - **Image crate**: Should this wrap the same `image` crate, with size limits on decode?

➡️ Yes. It is already in the dependency tree and covers all three.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
