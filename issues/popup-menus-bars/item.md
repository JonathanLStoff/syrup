---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@basic-widgets']
---

# Add popup menus and native menu bars

**TLDR:** Popup menus and native menu bars.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] `PopupMenu` with submenus, shortcuts and custom items
- [x] Native menu bars in standalone apps

## Design questions

❓ **Q1** - **Menus in plugins**: Should popup menus open as separate top-level windows so they can extend past the editor?

➡️ Yes. Small editors would clip them. Mobile and AUv3 draw them inside the view.

---

❓ **Q2** - **When to open a window**: Should a menu open in a window of its own only when the editor has no room for it?

➡️ Yes. A menu that fits stays inside, which opens faster and disturbs hosts less.

---

❓ **Q3** - **Linux menu bar**: Should apps on Linux draw the menu bar themselves instead of loading GTK?

➡️ Yes. GTK is large, and it clashes with hosts that use another version.

---

❓ **Q4** - **Custom lines in native bars**: Should native menu bars on Windows and macOS leave out lines that are components, such as sliders?

➡️ Yes. Those systems cannot show them there. Popup menus and drawn menu bars can.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T01:10:24Z · @claude

Built: Menu with submenus, shortcuts, headings, separators and component lines; popup windows on Windows, Linux and macOS; MenuBar; AppWindow::menus with native bars on Windows and macOS and Cmd+Q. Tried on Windows in an app and in a hosted CLAP, and on Linux in an app under Xvfb. Left: a run on a Mac. Under X11 without a window manager, the first click closes the menu again, because the server reports a lost focus.
