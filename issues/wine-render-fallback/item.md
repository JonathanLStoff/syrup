---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
parent: gpu-shaders-blurs-dithering
blocked_by: ['@software-renderer', '@native-2d-backends']
---

# Fall back safely when running under WINE

**TLDR:** Keeps drawing working under WINE.

## Scope

Part of `gpu-shaders-blurs-dithering`, which holds the full goal and references.

- [ ] Runtime WINE detection
- [ ] Avoid Direct2D 1.3 and use wgpu on Vulkan, then software

## Facts

- Testing needs a Linux machine with WINE and yabridge.

## Design questions

❓ **Q1** - **Override**: Should an environment variable force a renderer, so users can work around a bad driver?

➡️ Yes. It turns many support cases into a one-line fix.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
