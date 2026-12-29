---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: processors-and-hosting
labels: [gui]
parent: preset-manager-interop
blocked_by: ['@preset-manager-core', '@syrup-ui-controls', '@list-table-tree']
---

# Connect preset browsers to the PresetManager

## Scope

Part of `preset-manager-interop`, which holds the full goal and references.

- [x] `<syrup-preset-bar>` bindings
- [ ] Native preset browser component

## Design questions

❓ **Q1** - **Replacing and deleting**: Should saving under the name of an existing user preset show a Replace button, and should deleting need a second click?

➡️ Yes. Nobody loses a preset by accident, and no dialog window opens over the DAW.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:49:03Z · @claude

Shipped syrup-preset-bar, window.syrup.presets and usePresets, and drove them in a real window on Windows. Missing: the native preset browser, which waits for basic-widgets.
