---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: tauri-webview-ui-kit
labels: [gui, clap, vst3]
parent: wayland-plugins-webview-e2e
blocked_by: ['@wayland-windowing', '@webview-plugin-host', '@clap-export']
---

# Embed plugin editors in Wayland hosts

**TLDR:** Shows plugin windows in Wayland hosts.

## Scope

Part of `wayland-plugins-webview-e2e`, which holds the full goal and references.

- [ ] Subsurface embedding for CLAP, LV2 and VST3 hosts
- [ ] X11/XWayland when the host gives an X11 window

## Design questions

❓ **Q1** - **WebView on Wayland**: If WebKitGTK cannot embed in a foreign Wayland surface, should the WebView open in its own floating window there?

➡️ Yes. The editor still works, and native GUIs keep true embedding.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
