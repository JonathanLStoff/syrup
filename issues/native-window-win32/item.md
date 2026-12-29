---
created: 2026-12-28
updated: 2026-12-28
type: bug
status: open
priority: low
epic: gui-widgets-animation
---

# Open native windows on 32-bit Windows

**TLDR:** Plugins with native windows do not build for 32-bit Windows yet. Plugins with web windows do.

## Scope

- [ ] `syrup-gui-basics` compiles for `i686-pc-windows-msvc`, and a native window opens there
- [ ] The 32-bit exceptions in the `Makefile` (`NATIVE`) are gone

## Facts

- baseview 0.4.2 and its main branch pass an `isize` to `SetWindowLongPtrW` in `src/wrappers/win32/window/handle.rs`. On 32-bit Windows this function takes an `i32`.
- 64-bit Windows, on Intel and on ARM, is not affected.

## Design questions

❓ **Q1** - **Where to fix it**: Should the fix go to the baseview project first, with a fork of ours only if they do not take it?

➡️ Yes. It is one line, and a fork would need care for ever.
