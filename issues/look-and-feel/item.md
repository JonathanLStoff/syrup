---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@component-tree-input', '@text-shaping-fonts']
closed: 2026-12-28
---

# Add the LookAndFeel theming system

**TLDR:** Themes for the native widgets.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] Colors, fonts and per-widget drawing overrides
- [x] Themes inherited down the tree

## Design questions

❓ **Q1** - **Default theme**: Should SYRUP ship one neutral dark theme and one light theme, with dark as the default?

➡️ Yes. Most DAWs are dark, and two themes prove that theming works.

---

❓ **Q2** - **Custom drawing**: Should one `Look` trait draw every widget, with a standard method for each?

➡️ Yes. A plugin replaces only the methods it wants, and the rest keeps working.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T21:56:52Z · @issuectl

Theme with dark and light colors, inherited down the tree, and the Look trait. Checked with pictures of both themes and a replaced button.
