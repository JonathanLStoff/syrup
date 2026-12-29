---
created: 2026-12-28
updated: 2026-12-29
type: improvement
status: in-progress
priority: normal
---

# Recover when the web page's process crashes

## Description

crates/syrup-gui-extra/src/editor.rs: when the WebView's own process ends unexpectedly, the plugin window stays blank or shows the browser's error page until the user reopens it. Reload the page instead. wry reports this on macOS and iOS (with_on_web_content_process_terminate_handler); Windows needs ProcessFailed from webview2-com and Linux web-process-terminated.

**TLDR:** Reloads the plugin window if its browser process crashes.

## Scope

- [ ] Reload after a crash on Windows, macOS, iOS and Linux
- [x] Stop after repeated crashes and show the native controls or a message

## Design questions

❓ **Q1** - **Repeated crashes**: Should SYRUP stop reloading after three crashes within a minute?

➡️ Yes. A page that always crashes would otherwise reload forever.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T06:44:23Z · @claude

The window makes a new page when the WebView process ends, instead of reloading the old one: saved text would be out of date after a reload, and Windows cannot reload after its browser process ends. Run on macOS by killing the page's process: values, saved text and size come back, the third crash within a minute shows a message, and reopening works. Compiles for iOS and Windows but was not run there. Missing: Linux, which needs web-process-terminated from webkit2gtk and a Linux machine to compile it.
