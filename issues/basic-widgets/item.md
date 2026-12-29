---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@look-and-feel', '@native-child-windows']
---

# Add buttons, sliders, knobs, labels and combo boxes

**TLDR:** Native buttons, sliders, knobs, labels and menus.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] Linear and rotary sliders with fine adjustment, double-click reset and text entry
- [x] Labels, toggle buttons, combo boxes

## Design questions

❓ **Q1** - **Knob drag**: Should rotary knobs default to vertical drag, with Shift for fine adjustment?

➡️ Yes. This is what most plugins do.

---

❓ **Q2** - **Double click**: Should a double click on a knob reset it, and a double click on its text open a text field?

➡️ Yes. Most plugins reset this way. Enter opens the text field from the keyboard.

---

❓ **Q3** - **Space bar**: Should buttons react to Enter only, and leave the space bar to the DAW?

➡️ Yes. The space bar must still start playback after a click on a button.

---

❓ **Q4** - **Values**: Should widgets work with a `Value` trait that both plain numbers and plugin parameters implement?

➡️ Yes. The widgets then need no knowledge of plugins, and the host still gets each gesture.

---

❓ **Q5** - **Preset bar**: Should `syrup-audio-processors` have a ready preset bar (previous, next, list with search, favorites, save, delete, undo, A/B) for native windows?

➡️ Yes. Every plugin needs one.

---

❓ **Q6** - **Ready controls**: Should `EditorLink::control(id)` pick a labelled knob, switch or menu from the kind of the parameter?

➡️ Yes. It is the shortest way to a complete window, and `EditorLink::value` stays for custom ones.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q5: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q6: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T21:56:53Z · @claude

Checked by a program with input events and pictures, and in a VST3 host window on Windows. Open: a real DAW and macOS.
