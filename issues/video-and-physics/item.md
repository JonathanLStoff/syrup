---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: low
labels: [gui]
---

# Video Playback (vtome), Camera Capture & 2D Physics

## Goal

Implement `syrup-video` (built on first-party `vtome` plus cross-platform camera capture) and `syrup-box2d` (2D rigid-body physics engine and GUI integration).

## Scope

- **`syrup-video` (built on `vtome`)**:
  - Video playback leveraging `vtome`'s pure-Rust MP4/Matroska demuxer, OS-native H.264 decode/encode (VideoToolbox, Media Foundation, MediaCodec, GStreamer), AV1 support, `wgpu` surface compositing inside SYRUP windows/Tauri views, and sample-accurate `atome` audio clock synchronization.
  - Cross-platform camera capture (AVFoundation on macOS/iOS, Media Foundation on Windows, V4L2/PipeWire on Linux, Camera2/NDK on Android) delivering frames into `syrup-graphics` / `wgpu` textures.
- **`syrup-box2d`**:
  - Box2D-compatible 2D rigid-body physics world, fixtures, joints, collision callbacks, and SYRUP coordinate/debug-renderer bridge for interactive audio/visual UIs.

## Architecture References

- [ADR-0001](../../docs/adr/0001-vision-license-and-atome-foundation.md)
- [docs/modules.md](../../docs/modules.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `video-playback`: Play video with vtome inside SYRUP
- `camera-capture`: Capture camera video in vtome
- `box2d-physics`: Add the 2D physics crate
