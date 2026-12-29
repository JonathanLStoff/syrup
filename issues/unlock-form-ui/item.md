---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [gui]
parent: mobile-iap-and-unlock-ui
blocked_by: ['@license-activation-flow', '@syrup-ui-controls', '@text-editor-widget']
---

# Build the unlock dialogs

**TLDR:** Ready-made license entry screens.

## Scope

Part of `mobile-iap-and-unlock-ui`, which holds the full goal and references.

- [ ] `<syrup-unlock-modal>` in `@syrup/ui`
- [ ] Native `OnlineUnlockForm`

## Design questions

❓ **Q1** - **Dialog blocking**: Should the dialog be dismissible, so a locked plugin can still be opened and looked at?

➡️ Yes. A user must be able to reach the rest of their session.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
