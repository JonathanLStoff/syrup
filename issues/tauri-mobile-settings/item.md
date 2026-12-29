---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: tauri-webview-ui-kit
---

# Show audio and MIDI settings on phones

**TLDR:** Lets phone users choose audio and MIDI devices.

## Scope

Part of `tauri-webview-ui-kit`. Split from `tauri-standalone-shell`.

- [ ] A way to open the settings page on a phone
- [ ] Ask for the microphone permission when the user turns the input on

## Facts

- Computers open the settings in a second window (`crates/tauri-plugin-syrup/src/shell.rs`). Phones have one window, so they use the default devices for now.

## Design questions

❓ **Q1** - **Where the settings open**: Should the settings cover the plugin page and have a button that returns to it?

➡️ Yes. A phone app has only one window.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
