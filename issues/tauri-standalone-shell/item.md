---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: high
epic: tauri-webview-ui-kit
labels: [gui]
blocked_by: ['@js-bridge-resources', '@standalone-runner', '@tauri-mobile-check']
---

# Run standalone apps on Tauri v2

**TLDR:** Runs standalone apps on Tauri.

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [ ] Windows, macOS, Linux, iOS and Android shells
- [x] Same frontend and bridge as the plugin build

## Facts

- Tauri mobile builds for iOS need a Mac.

## Design questions

❓ **Q1** - **Tauri permissions**: Should the shell expose only SYRUP's bridge commands by default, with file system and shell access opt-in?

➡️ Yes. The UI needs no more than that.

---

❓ **Q2** - **A Tauri plugin of its own**: Should the shell be a crate named `tauri-plugin-syrup` with its own workspace?

➡️ Yes. Tauri 2.13 needs Rust 1.92 and `wry` 0.58. Inside the main workspace it would raise the minimum Rust version of every plugin with a web window, which is 1.85 today.

---

❓ **Q3** - **Two standalone shells**: Should the smaller `syrup::standalone` stay the default for computers, with Tauri for phones and apps that need its plugins?

➡️ Yes. Both share the same page, bridge, device settings and saved state, so an app can change from one to the other.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T20:39:52Z · @claude

crates/tauri-plugin-syrup works on Windows (parameters, state, settings, blocked commands and web access checked) and starts on Linux. Its Rust code compiles for Android. macOS, iOS and a real phone are unchecked.
