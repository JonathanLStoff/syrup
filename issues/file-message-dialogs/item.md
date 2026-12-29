---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@native-child-windows']
---

# Add file choosers and native message boxes

**TLDR:** Native open, save and message dialogs.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [ ] `FileChooser` and `NativeMessageBox` with button roles
- [ ] Asynchronous only

## Design questions

❓ **Q1** - **Dialog crate**: Should this use the `rfd` crate on desktop, with direct OS calls on iOS and Android?

➡️ Yes. It covers the three desktop systems, including the Linux portal.

---

❓ **Q2** - **Button labels**: Should message boxes use only the standard buttons that the system names itself (OK, Cancel, Yes, No)?

➡️ Yes. Custom labels on Windows need a newer system library that a plugin cannot count on inside a DAW.

---

❓ **Q3** - **Where dialogs live**: Should the dialogs be an optional part of `syrup-events`, so that web and native windows can both use them?

➡️ Yes. Neither kind of window then has to load the other.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T02:42:53Z · @claude

Open, save and message dialogs work on Windows, checked by answering real dialogs from a script. The macOS and Linux code only compiles so far. Left: iOS and Android, which need their own system calls.
