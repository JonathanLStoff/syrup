---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@graphics-context-wgpu', '@software-renderer']
---

# Add the Direct2D and CoreGraphics backends

**TLDR:** Draws with the built-in Windows and Apple graphics systems.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [ ] Direct2D with a CPU backup image for pixel reads
- [ ] CoreGraphics on macOS and iOS

## Design questions

❓ **Q1** - **Direct2D / CoreGraphics backend priority**: Should Direct2D (Windows) and CoreGraphics (Apple) backends be opt-in Cargo features (`backend-direct2d`, `backend-coregraphics`) alongside default `wgpu` + software, or compiled by default on their platforms?

➡️ Opt-in Cargo features (`backend-direct2d`, `backend-coregraphics`) with unified `wgpu` + software as default so rendering output is pixel-consistent across all 5 platforms out of the box.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
