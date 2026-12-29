---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [gui]
---

# 2D Graphics, Variable Fonts, Vector Codecs & GPU/OpenGL

## Goal

Implement SYRUP's cross-platform 2D vector graphics, typography, image/SVG codecs, and explicit OpenGL/ES rendering crates (`syrup-graphics`, `syrup-opengl`) across all 5 Tier 1 platforms.

## Scope

- **Rendering Backends (`syrup-graphics`)**:
  - Primary unified **`wgpu`** 2D vector renderer (Metal, Vulkan, DX12/DX11, GLES) working identically across Windows, macOS, Linux (X11 + Wayland), iOS, and Android.
  - SIMD-vectorized CPU **Software** fallback (`PixelARGB` auto-vectorized layout).
  - Optional OS-native accelerated backends: **Direct2D** on Windows (with CPU backup image as source of truth for direct pixel reads) and **CoreGraphics** on macOS/iOS.
- **Explicit GPU Contexts (`syrup-opengl`)**:
  - Desktop OpenGL and automatic OpenGL ES selection on embedded Linux / iOS / Android (`opengl-es` feature) inside SYRUP windows and DAW child views.
- **Typography & Shaping**:
  - HarfBuzz-compatible full Unicode text shaping (`rustybuzz` / HarfBuzz 15 parity) with **Variable Fonts** (dynamic weight, width, slant, and custom axes).
- **Image & Vector Codecs**:
  - Built-in encode/decode for **PNG**, **JPEG**, **GIF**, and a **headless SVG parser/renderer** usable at build time without GUI dependencies.

## Architecture References

- [ADR-0003](../../docs/adr/0003-graphics-webview-dsp-and-tooling.md)
- [docs/modules.md](../../docs/modules.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `graphics-context-wgpu`: Build the GraphicsContext and wgpu renderer
- `software-renderer`: Add the CPU software renderer
- `native-2d-backends`: Add the Direct2D and CoreGraphics backends
- `opengl-contexts`: Add explicit OpenGL and OpenGL ES contexts
- `text-shaping-fonts`: Add text shaping and variable fonts
- `image-codecs`: Decode and encode PNG, JPEG and GIF
- `svg-renderer`: Add the headless SVG parser and renderer
