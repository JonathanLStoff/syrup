---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@component-tree-input']
closed: 2026-12-28
---

# Build syrup-animation

**TLDR:** Smooth animations for interfaces.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] `Animator`, `Timeline` for sets, `Animation` for one value
- [x] `Easing`, `Spring`, updates with each picture through `Tree::frame`

## Design questions

❓ **Q1** - **Reduced motion**: Should animations follow the OS reduced-motion setting by default?

➡️ Yes. It is an accessibility setting, and apps can override it.

---

❓ **Q2** - **Time source**: Should animations run on the frame events of the window instead of a timer of their own?

➡️ Yes. They then move once for each picture, and an idle window stays asleep.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T21:59:44Z · @issuectl

syrup-animation with easing, springs, timelines and an animator, used by the native components. Reduced motion follows the system. Android cannot be asked by a library, so an app sets Motion there.
