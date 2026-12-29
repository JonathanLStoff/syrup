---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: tauri-webview-ui-kit
---

# Show audio and MIDI settings on phones

**TLDR:** Lets phone users choose audio and MIDI devices.

## Scope

Part of `tauri-webview-ui-kit`. Split from `tauri-standalone-shell`.

- [x] A way to open the settings page on a phone
- [x] Ask for the microphone permission when the user turns the input on

## Facts

- Computers open the settings in a second window (`crates/tauri-plugin-syrup/src/shell.rs`). Phones have one window, so they use the default devices for now.

## Design questions

❓ **Q1** - **Where the settings open**: Should the settings cover the plugin page and have a button that returns to it?

➡️ Yes. A phone app has only one window.

---

❓ **Q2** - **How both pages share the window**: Should an outer page with a bar show the plugin and the settings in frames?

➡️ Yes. The plugin page gets its true height, and it keeps its state while the settings are open.

---

❓ **Q3** - **Status bar**: Should the space behind the status bar take the plugin's color only when the text of the bar stays readable on it?

➡️ Yes. Tauri cannot change the color of that text.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-29, Q2 and Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T07:30:52Z · @claude

Not started: a phone build of the example needs the Tauri command-line tool (tauri ios init), which is not installed on the owner's Mac, so nothing could be tested. The place to change is Shell::update in crates/tauri-plugin-syrup/src/shell.rs, which only opens the settings on computers.

### 2026-12-29T18:35:25Z · @claude

Phones show the settings over the plugin page with a Done button (phone.rs, phone.html and phone.js in crates/tauri-plugin-syrup). The app asks iOS for the microphone when the input is turned on, starts the audio again after the answer, and explains a refusal (session.rs and devices.rs in syrup-audio-plugin-client, so the normal app does this too). On Android the settings page asks. Seen in the iPhone 17 simulator: first start, settings, the question, the refusal. Not checked: Done, landscape, Android, a real phone.

### 2026-12-29T18:35:46Z · @claude

Done, the back gesture and the landscape size work in a desktop browser with stand-in pages. The plugin page keeps its state.
