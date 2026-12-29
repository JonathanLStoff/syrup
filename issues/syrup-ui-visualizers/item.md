---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: tauri-webview-ui-kit
labels: [gui]
blocked_by: ['@telemetry-channel', '@syrup-ui-controls']
closed: 2026-12-28
---

# Build the @syrup/ui meter, scope and spectrum

**TLDR:** Ready-made web meters, scopes and spectrum.

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [x] `<syrup-meter>`, `<syrup-scope>`, `<syrup-spectrum>`

## Design questions

❓ **Q1** - **Drawing method**: Should these draw with Canvas 2D first, adding WebGL only if measurements show a need?

➡️ Yes. It works in every WebView and is much simpler.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T14:36:18Z · @issuectl

Shipped syrup-meter, syrup-scope and syrup-spectrum, drawn with Canvas 2D. A half-scale 1 kHz tone read -6.02 dB on the meter and peaked at 995 Hz in the spectrum.
