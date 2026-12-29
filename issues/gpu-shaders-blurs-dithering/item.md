---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: graphics-text-opengl
labels: [gui]
---

# Cross-platform GPU shader pipeline (wgpu), fast blurs/shadows, dithering, BiDi text, animated codecs, and WINE fallback

## Goal

Make `syrup-graphics` a genuinely modern GPU-first 2D/3D/compute graphics layer across all platforms—eliminating legacy OpenGL deprecation, slow shadow blurs, gradient banding, missing image codecs, and Windows-under-WINE rendering crashes.

## Scope

- **Cross-Platform GPU Shaders & Compute (`wgpu` / WGSL)**:
  - Official public **WGSL shader & compute pipeline API** compiling natively to **Metal** (macOS/iOS), **Vulkan** (Linux/Android/Windows), **Direct3D 12/11** (Windows), and **WebGPU** (WASM) — supporting 60–120 fps visualizers, custom 2D/3D spatial UIs, and GPU-accelerated audio visualization without deprecated macOS OpenGL.
- **Modern Vector UI Effects**:
  - Fast GPU & SIMD-CPU **layered drop shadows, inner shadows, path/text blurs, and real-time backdrop blur** (Figma/CSS quality).
  - Automatic **gradient dithering** to eliminate 8-bit color banding on smooth audio UI panels.
- **Full International Typography**:
  - HarfBuzz-compatible shaping + **full Unicode BiDi (RTL/LTR)**, **OpenType feature toggles** (tabular numerals for meters/readouts, ligatures), **variable font axes**, and a shared GPU/CPU **glyph cache**.
- **Expanded Image & Vector Codecs**:
  - Built-in **PNG, JPEG, static & animated GIF, static & animated WebP, BMP, headless SVG** (`Drawable` decoupled from GUI widgets), plus a **pluggable custom image codec registry**.
- **WINE / yabridge Resilience**:
  - Automatic runtime WINE detection on Windows that cleanly switches away from incompatible Direct2D 1.3 paths to software/`wgpu`-Vulkan fallback so Windows plugins run reliably under Linux WINE/yabridge.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `wgsl-shader-api`: Expose a public WGSL shader and compute API
- `blur-shadow-effects`: Add fast shadows and blurs
- `gradient-dithering`: Dither gradients to remove banding
- `bidi-glyph-cache`: Add bidirectional text, OpenType features and a glyph cache
- `extended-image-codecs`: Add WebP, BMP, animated images and a codec registry
- `wine-render-fallback`: Fall back safely when running under WINE
