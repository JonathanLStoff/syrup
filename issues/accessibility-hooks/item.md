---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@basic-widgets', '@popup-menus-bars', '@list-table-tree']
---

# Make the widgets work with screen readers

**TLDR:** Makes the native widgets work with screen readers.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [ ] UI Automation, NSAccessibility, UIAccessibility, AT-SPI and Android
- [x] Includes `PopupMenu` and `TreeView`

## Design questions

❓ **Q1** - **Accessibility crate strategy**: Should `syrup-gui-basics` delegate native screen-reader bridges (UIA, NSAccessibility, AT-SPI, Android) through `accesskit` behind SYRUP's accessibility trait?

➡️ Yes — use `accesskit` behind SYRUP's accessibility traits to cover Windows, macOS, Linux, iOS, and Android from one tree model.

---

❓ **Q2** - **Phones**: Should VoiceOver and TalkBack on phones get their own ticket, `accessibility-phones`?

➡️ Yes. SYRUP has no native window on phones yet, so there is nothing to connect.

---

❓ **Q3** - **Menus and lists**: Should lists tell screen readers only about the rows in view?

➡️ Yes. A list can have 100,000 rows. Each row says its number and how many there are, and arrow keys scroll.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T01:27:08Z · @claude

Built with accesskit: Component::describe and act, Description, Tree::set_access_name. All widgets, menus, presets and the native example plugins take part. Read and controlled through UI Automation on Windows, in an app and in a hosted CLAP, and through AT-SPI on Linux. Left: a run on a Mac, and phones (accessibility-phones).
