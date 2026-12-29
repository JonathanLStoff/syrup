---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@basic-widgets']
---

# Add the text editor widget

**TLDR:** Native text input.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [ ] Single and multi-line editing, selection, clipboard, undo
- [ ] Input method (IME) support

## Design questions

❓ **Q1** - **Host shortcuts**: When a text field is not focused, should unhandled keys go back to the DAW?

➡️ Yes. The space bar must still start playback.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
