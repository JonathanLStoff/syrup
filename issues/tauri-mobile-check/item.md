---
created: 2026-12-28
updated: 2026-12-29
type: task
status: in-progress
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
- The iOS app builds with plain cargo and runs in the iPhone simulator. `tauri ios init`, which makes the Xcode project for a real phone, needs `xcodegen`, which is not on the owner's Mac.
- `crates/tauri-plugin-syrup/example` is the app to use.

## Design questions

❓ **Q1** - **Which phone**: May an agent install the example on the phone that is connected to this computer?

➡️ Yes, after you say so. It is your own phone, so nothing was installed on it.

## Comments

### 2026-12-29T18:35:25Z · @claude

The example runs in the iPhone 17 simulator. Two faults kept it from working: syrup-audio-plugin-client did not compile for iOS with only the feature app, and the shell refused its own syrup:// address, which never equals itself as a Url origin. The second also affected macOS and Linux. The Mac app starts, but its page has not been seen yet. Android has not been tried.

### 2026-12-29T18:46:08Z · @claude

iPhone 17 simulator, landscape: the gear opens the settings, Done closes them, and the plugin page comes back with the changed value (Ratio 13.3 : 1). The audio input stayed off. Not checked: a real iPhone or iPad, the Android app, and the page of the Mac app.
