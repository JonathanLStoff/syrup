---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: video-and-physics
labels: [gui]
blocked_by: ['@component-tree-input', '@graphics-context-wgpu']
---

# Play video with vtome inside SYRUP

**TLDR:** Plays video inside SYRUP windows.

## Scope

Part of `video-and-physics`, which holds the full goal and references.

- [ ] MP4 and Matroska, H.264 through the OS, AV1
- [ ] Drawn in SYRUP windows and Tauri views, synced to the audio clock

## Facts

- `vtome` 0.3.15 has `embed`, `tauri` and `atome` features for this.

## Design questions

❓ **Q1** - **Video in plugins**: Should video work inside plugin editors, not only in standalone apps?

➡️ Yes. `vtome`'s `embed` feature draws in a window it does not own.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
