---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
parent: gpu-shaders-blurs-dithering
blocked_by: ['@graphics-context-wgpu', '@software-renderer']
---

# Dither gradients to remove banding

**TLDR:** Removes visible bands from gradients.

## Scope

Part of `gpu-shaders-blurs-dithering`, which holds the full goal and references.

- [ ] On by default for GPU and CPU output

## Design questions

❓ **Q1** - **Dither pattern**: Should the pattern be fixed in place (blue noise) instead of changing each frame?

➡️ Yes. A fixed pattern does not shimmer and does not force repaints.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
