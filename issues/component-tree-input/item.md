---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@graphics-context-wgpu', '@message-loop']
---

# Build the Component tree, input and focus

**TLDR:** The base for native interfaces: layout tree, mouse, keyboard and focus.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] Retained hierarchy, hit testing, repaint
- [x] Keyboard, mouse and stylus input, focus traversal
- [x] `ComponentPaintDiagnostics`

## Design questions

❓ **Q1** - **Component ownership**: Should the tree own its components and give out lightweight IDs, instead of `Rc<RefCell<...>>` references?

➡️ Yes. IDs avoid borrow panics and reference cycles, which matter in a DAW process.

---

❓ **Q2** - **Changing other components**: While a component handles an event, should it be taken out of the tree so that it can change all other components?

➡️ Yes. Rust allows it without locks or `RefCell`, and a panic in one component leaves the tree working.

---

❓ **Q3** - **Unhandled keys**: Should keys that no component wants, except Tab, be reported as unused, so that the DAW gets them?

➡️ Yes. The space bar then still starts playback.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
