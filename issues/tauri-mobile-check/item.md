---
created: 2026-12-28
updated: 2026-12-28
type: task
status: open
priority: normal
epic: tauri-webview-ui-kit
---

# Build and check the Tauri shell on Android and iOS

**TLDR:** Runs the Tauri example on a phone.

## Scope

Part of `tauri-webview-ui-kit`. Split from `tauri-standalone-shell`.

- [ ] Android package built and run
- [ ] iOS app built and run

## Facts

- The Rust code passes clippy for `aarch64-linux-android`. No package was built, because the Android SDK here has only the NDK and the command-line tools.
- iOS needs a Mac.
- `crates/tauri-plugin-syrup/example` is the app to use.

## Design questions

❓ **Q1** - **Which phone**: May an agent install the example on the phone that is connected to this computer?

➡️ Yes, after you say so. It is your own phone, so nothing was installed on it.
