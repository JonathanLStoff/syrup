---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: video-and-physics
labels: [gui]
blocked_by: ['@video-playback']
---

# Capture camera video in vtome

**TLDR:** Live camera video, in vtome.

## Scope

Part of `video-and-physics`, which holds the full goal and references.

- [ ] AVFoundation, Media Foundation, V4L2/PipeWire and Camera2
- [ ] Frames delivered as `wgpu` textures

## Facts

- Testing needs a camera on each platform.

## Design questions

❓ **Q1** - **Upstream camera capture into `vtome`**: Should cross-platform camera capture live in `vtome` (exposed through `syrup-video`) or exclusively inside `syrup-video`?

➡️ Upstream camera capture into `vtome` so both `vtome` and `syrup-video` share one frame/surface pipeline.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
