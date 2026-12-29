---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: tauri-webview-ui-kit
labels: [gui, rt-safety]
blocked_by: ['@js-bridge-resources', '@rt-lockfree-primitives']
---

# Stream meter and scope data to the WebView

**TLDR:** Sends meter data to the web interface quickly.

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [x] Binary channel at 60 frames per second across several instances
- [x] Paused when the editor is hidden

## Design questions

❓ **Q1** - **High-rate meter/scope/spectrum streaming to `@syrup/ui`**: Should 60 fps meter/oscilloscope/FFT data flow over a compact binary base64/ArrayBuffer custom-protocol poll (or binary IPC frame) rather than JSON events to keep UI CPU low across multiple plugin instances?

➡️ Yes — use a binary ring-buffer snapshot channel (`ArrayBuffer` / custom `syrup://telemetry` frame) for scopes, spectra, and meters, reserving JSON IPC for discrete parameter/preset messages.

---

❓ **Q2** - **Computing the spectrum**: Should Rust compute the spectrum and send finished levels, instead of sending samples for JavaScript to analyze?

➡️ Yes. It is faster, and native interfaces can use the same code.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:36:18Z · @claude

Ran at 144 frames per second in one window. Several instances at once and the pause while hidden have not been measured.
