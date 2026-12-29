---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: normal
epic: gui-widgets-animation
labels: [gui]
---

# Declarative native UI, CSS styling, hot reload, built-in audio visualizers, live inspector, and frame/DSP profiler

## Goal

Eliminate imperative GUI boilerplate and debugging guesswork in `syrup-gui-basics` and `syrup-audio-utils` with **declarative layouts & stylesheets**, **built-in native audio visualizers**, a **Figma-style live component inspector**, and a **non-intrusive frame & DSP profiler**.

## Scope

- **Declarative UI, Styling & Ergonomics**:
  - Declarative component tree builder + CSS/token stylesheet engine (`FlexBox` with `gap`, `Grid`, `contentBounds`, padding/margins, hover/focus/active states) with **sub-pixel floating-point `Rect<f32>` bounds**.
  - Dev-mode **style/layout hot reload** without recompiling DSP.
  - **Thread-safe `repaint()`** backed by lock-free atomic dirty flags coalesced onto `VBlankAttachment` (hardware refresh timestamps, Chromium cubic-bezier & spring easings).
- **Built-In Native Audio Visualizers (`syrup-audio-utils`)**:
  - Ready-made native widgets matching `@syrup/ui`: peak/RMS/LUFS/GR meters, oscilloscopes, FFT spectrum analyzers, interactive EQ/filter curves, background-rendered `AudioThumbnail` / `AudioThumbnailCache`, and `MPEKeyboardComponent`.
- **Live Inspector & Non-Intrusive Profiler**:
  - Built-in debug **Live Component Inspector** overlay (inspect component hierarchy, bounds, margins, styles, and resize live in-place).
  - **Non-intrusive Frame & DSP Profiler**: rolling **p50 / p95 / p99** frame-time histograms split by self / child / framework time, plus optional **Perfetto** trace export for correlated audio-thread + UI-thread timelines.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `declarative-ui-styles`: Add declarative layouts, stylesheets and hot reload
- `native-visualizers`: Add native meters, scopes, spectrum and waveform views
- `inspector-profiler`: Add the live inspector and frame/DSP profiler
