---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: tauri-webview-ui-kit
labels: [gui]
parent: wayland-plugins-webview-e2e
blocked_by: ['@webview-plugin-host']
closed: 2026-12-28
---

# Make WebView editors cheap and stable

**TLDR:** Keeps web plugin windows fast and stable.

## Scope

Part of `wayland-plugins-webview-e2e`, which holds the full goal and references.

- [x] Shared WebView2 environment
- [x] State kept across minimize and reopen, no white screens
- [x] Keyboard focus returned to the DAW

## Design questions

❓ **Q1** - **Windows WebView2 shared environment pooling**: Should multiple instances of a SYRUP plugin inside the same DAW process automatically share one WebView2 user-data environment (drastically cutting per-instance RAM and startup time)?

➡️ Yes — pool one shared WebView2 environment per plugin vendor/process by default with an opt-out for strict isolation.

---

❓ **Q2** - **Keyboard focus**: Should the keyboard go back to the DAW after each mouse click in the plugin, except in text fields and lists?

➡️ Yes. The space bar then still starts playback. People who move through the plugin with Tab keep the keyboard there.

---

❓ **Q3** - **Page state**: Should pages choose what to keep when the window closes (`syrup.keep`), instead of SYRUP keeping each closed page in memory?

➡️ Yes. A hidden page costs tens of megabytes for each plugin, and a project can hold a hundred.

---

❓ **Q4** - **Kept state in projects**: Should these kept values stay out of the saved project?

➡️ Yes. Opening another tab would otherwise mark the project as changed.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:36:18Z · @claude

Focus returns to the host, and instances share one WebView2 data folder. The page reloads when a window is reopened, so page-only state is lost. An opt-out for isolation is missing.

## Resolution

### 2026-12-28T19:09:39Z · @issuectl

Pages keep state across reopening with syrup.keep and useKept, and WebEditor::isolated turns sharing off. Checked with 15 reopenings in a CLAP host.
