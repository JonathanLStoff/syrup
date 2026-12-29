---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: tauri-webview-ui-kit
labels: [gui, infra]
parent: wayland-plugins-webview-e2e
blocked_by: ['@syrup-ui-controls']
---

# Build the WebView end-to-end test driver

**TLDR:** Tests web interfaces automatically.

## Scope

Part of `wayland-plugins-webview-e2e`, which holds the full goal and references.

- [ ] `syrup-webview-driver` to operate `@syrup/ui` controls and check parameter round trips in CI

## Design questions

❓ **Q1** - **Driver method**: Should the driver use SYRUP's own bridge to simulate input, instead of a separate WebDriver on each OS?

➡️ Yes. WebDriver support is uneven across WebView engines, and one method then covers all of them.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
