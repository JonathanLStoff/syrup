---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@workspace-crate-layout']
---

# Decode and encode PNG, JPEG and GIF

**TLDR:** Reads and writes PNG, JPEG and GIF.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [x] Headless codecs, usable in build scripts

## Facts

- `vtome` already uses the `image` 0.25 crate.

## Design questions

❓ **Q1** - **Image crate**: Should this wrap the same `image` crate, with size limits on decode?

➡️ Yes. It is already in the dependency tree and covers all three.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T06:50:48Z · @claude

Added Image::decode, decode_with, encode and to_rgba to syrup-graphics behind the codecs feature (syrup feature images). It needs no window or graphics card, so build scripts can use it. Decoding has limits for the side and the memory, and turns photos by their EXIF orientation. Tested with a test program: PNG, JPEG and GIF both ways, files made by macOS, cut and changed files, a file that claims to be huge. JPEG and GIF files that are cut short can still give a partial picture. Also fixed Image::from_rgba: it took the colors as already multiplied by alpha, so half-transparent images were drawn too bright. Checked on the processor and on the graphics card.
