---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: tauri-webview-ui-kit
labels: [gui]
parent: wayland-plugins-webview-e2e
blocked_by: ['@native-child-windows']
---

# Support native Wayland windows

**TLDR:** Native windows on Wayland.

## Scope

Part of `wayland-plugins-webview-e2e`, which holds the full goal and references.

- [ ] Weston, Mutter, KWin and Hyprland, loaded at runtime
- [ ] Fractional scaling, CJK input, XDG portals, GL ES and Vulkan surfaces

## Facts

- Testing needs a Linux desktop session. This PC runs Windows.

## Design questions

❓ **Q1** - **Session choice**: Should standalone apps use Wayland when available and X11 otherwise, with an override variable?

➡️ Yes. This is the normal order on current distros.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
