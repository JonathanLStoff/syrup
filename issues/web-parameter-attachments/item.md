---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: tauri-webview-ui-kit
labels: [gui, host]
blocked_by: ['@js-bridge-resources', '@parameters-state']
closed: 2026-12-28
---

# Bind web controls to plugin parameters

## Scope

Part of `tauri-webview-ui-kit`, which holds the full goal and references.

- [x] Web slider, combo box and toggle attachments
- [x] Automation gestures, no feedback loops

## Design questions

None: these mirror the native attachments and use the bridge defined in `js-bridge-resources`.

## Resolution

### 2026-12-28T14:36:18Z · @issuectl

Shipped attach() for plain range, checkbox and select controls, plus useParam and useSyrupEvent for React. A drag sends one begin and one end.
