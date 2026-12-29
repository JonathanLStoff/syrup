---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: tauri-webview-ui-kit
labels: [gui]
blocked_by: ['@webview-plugin-host', '@binary-asset-embedding']
closed: 2026-12-28
---

# Build the Rust to JavaScript bridge and syrup:// assets

**TLDR:** Connects the React interface to the Rust code.

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [x] `evaluateJavascript()`, `emitEventIfBrowserIsVisible()`, event listeners, initialisation data and user scripts
- [x] `syrup://` serving HTML, JS, CSS and WASM from embedded assets

## Design questions

❓ **Q1** - **Remote pages**: Should the bridge be available only to `syrup://` pages, plus a local dev server in debug builds?

➡️ Yes. A remote page must not control the plugin.

---

❓ **Q2** - **Outside content**: Should plugin pages be blocked from loading any script, font or data from the internet?

➡️ Yes. An outside script could control the plugin, and plugins must work offline. Rust code can still use the web.

---

❓ **Q3** - **Development server not running**: Should debug builds show the embedded page when the development server does not run?

➡️ Yes. The plugin still works, instead of showing a browser error.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:36:18Z · @issuectl

Shipped window.syrup, syrup:// files, events both ways and start data. Outside pages, scripts and malformed messages are refused. Checked in a real window on Windows.

### 2026-12-28T18:05:32Z · @issuectl

window.syrup, syrup:// files, start data, scripts and events both ways.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._
