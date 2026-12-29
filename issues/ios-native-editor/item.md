---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: gui-widgets-animation
blocked_by: ['@auv3-export']
---

# Open native editors on iOS

**TLDR:** Shows Rust-drawn plugin windows on iPhone and iPad.

## Scope

`ChildWindow` in `crates/syrup-gui-basics/src/window.rs` uses `baseview`, which has no iOS support.

- [ ] A child view inside a `UIView`
- [ ] Touch and pencil input as `Event`
- [ ] Drawing with Metal through `WindowRenderer`

## Design questions

❓ **Q1** - **Own view code**: Should SYRUP make the `UIView` itself with `objc2-ui-kit`, instead of adding iOS to `baseview`?

➡️ Yes. The view is small, and a change to `baseview` would need its owners to accept it.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
