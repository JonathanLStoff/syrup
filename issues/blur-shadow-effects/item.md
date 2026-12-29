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

# Add fast shadows and blurs

**TLDR:** Fast shadows and blurs.

## Scope

Part of `gpu-shaders-blurs-dithering`, which holds the full goal and references.

- [ ] Layered drop and inner shadows, path and text blur, backdrop blur
- [ ] GPU and CPU versions

## Design questions

❓ **Q1** - **CPU blur**: Should the CPU version use a fast approximation (three box passes) instead of a true Gaussian?

➡️ Yes. The difference is hard to see, and cost no longer grows with radius.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
