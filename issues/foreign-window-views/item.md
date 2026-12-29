---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: tauri-webview-ui-kit
labels: [gui]
parent: wayland-plugins-webview-e2e
blocked_by: ['@native-child-windows']
---

# Host foreign native views inside SYRUP components

## Scope

Part of `wayland-plugins-webview-e2e`, which holds the full goal and references.

- [ ] `HwndComponent`, `NsViewComponent`, `UiViewComponent`, `AndroidViewComponent`, `XEmbedComponent` and Wayland subsurface

## Design questions

None: each component wraps one OS mechanism with no behavior choice.
