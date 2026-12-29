---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
parent: gpu-shaders-blurs-dithering
blocked_by: ['@image-codecs', '@svg-renderer']
---

# Add WebP, BMP, animated images and a codec registry

**TLDR:** WebP, BMP and animated images.

## Scope

Part of `gpu-shaders-blurs-dithering`, which holds the full goal and references.

- [ ] Animated GIF and WebP playback
- [ ] `Drawable` independent of widgets
- [ ] Registry for custom codecs

## Design questions

❓ **Q1** - **WebP writing**: Should WebP support decode everything but encode lossless only?

➡️ Yes. The pure-Rust encoder is lossless only, and UI assets rarely need more.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
