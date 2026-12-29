---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: tauri-webview-ui-kit
labels: [gui, infra]
---

# Native Linux Wayland for plugins & WebView, foreign window embedding, and WebView E2E test harness

## Goal

Close the Linux Wayland and WebView reliability gaps across `syrup-gui-extra` and `syrup-gui-basics`: native **Wayland for both Standalone AND plugin editors/WebViews**, foreign native window embedding across all OSes, WebView lifecycle resilience, and a built-in **E2E WebView test driver**.

## Scope

- **First-Class Native Linux Wayland (Standalone + Plugins + WebView)**:
  - Runtime-loaded native Wayland client supporting Weston, Mutter, KWin, and Hyprland with fractional HiDPI scaling, CJK IME, XDG Desktop Portal (file dialogs/screenshots), and OpenGL ES / `wgpu` Vulkan surfaces.
  - Native Wayland child-surface / subsurface embedding for Wayland-native CLAP/LV2/VST3 hosts, with seamless automatic X11/XWayland fallback when a DAW host provides an X11 window ID.
- **Foreign Native Window Embedding (`syrup-gui-extra`)**:
  - Cross-platform native view host components: `HwndComponent` (Windows), `NsViewComponent` / `UiViewComponent` (macOS/iOS), `AndroidViewComponent` (Android), and `XEmbedComponent` / Wayland subsurface (Linux).
- **WebView UX Hardening & E2E Driver**:
  - Shared WebView2 environment pooling (minimizing per-instance RAM overhead on Windows), minimize/restore state preservation (preventing white-screen reload bugs), and consistent keyboard/focus forwarding back to the host DAW.
  - Built-in **`syrup-webview-driver`** headless/automated E2E test harness to drive `@syrup/ui` components and verify Rust↔JS parameter round-trips in CI.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `wayland-windowing`: Support native Wayland windows
- `wayland-plugin-embedding`: Embed plugin editors in Wayland hosts
- `foreign-window-views`: Host foreign native views inside SYRUP components
- `webview-lifecycle`: Make WebView editors cheap and stable
- `webview-e2e-driver`: Build the WebView end-to-end test driver
