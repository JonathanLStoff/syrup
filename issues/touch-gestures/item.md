---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@component-tree-input', '@native-child-windows']
---

# Add touch and trackpad gestures

**TLDR:** Tap, drag, pinch and scroll.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [ ] Tap, drag, pinch and scroll on all platforms
- [ ] Opt-in raw multi-touch on `TopLevelWindow` and `AudioProcessorEditor`
- [ ] Linux XInput multi-touch

## Design questions

❓ **Q1** - **Two fingers, two knobs**: Should two fingers be able to move two controls at the same time by default?

➡️ Yes. Touch users expect it on a mixer or synth panel.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
