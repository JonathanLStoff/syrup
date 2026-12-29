---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: tauri-webview-ui-kit
labels: [gui]
blocked_by: ['@native-child-windows', '@processor-editors']
---

# Embed a WebView inside plugin editors

**TLDR:** Shows the React interface inside a DAW.

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [ ] `wry` child views in `HWND`, `NSView`, `UIView` and X11/GTK parents
- [x] Several instances per process, clean open and close
- [x] WebView2 with an optional static loader, WKWebView, WebKitGTK 4.1/4.0, Android WebView

## Design questions

❓ **Q1** - **Missing WebView2**: When the WebView2 runtime is missing, should the editor show a message with an install link and the generic parameter editor?

➡️ Yes. The plugin stays usable instead of opening a blank window.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T14:36:18Z · @claude

Works on Windows and on Ubuntu 22.04 (X11) in small test hosts: drag, resize and repeated open and close. macOS and iOS are only type-checked. Missing: the message and native controls when WebView2 is absent, a static loader, and Android.

### 2026-12-28T19:09:39Z · @claude

Missing WebView2 now gives a message, a download button and native sliders, checked in a small CLAP host. The WebView2 loader is always linked statically. Left: run it on macOS and iOS. Android has no plugin hosts, so its WebView belongs to tauri-standalone-shell.
