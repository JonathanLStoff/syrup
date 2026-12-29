---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@component-tree-input']
---

# Open native windows standalone and inside DAWs

**TLDR:** Opens plugin windows inside DAWs and as normal windows.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] Child views from `HWND`, `NSView` and X11 handles (`UIView` is in `ios-native-editor`)
- [x] Top-level windows through the standalone app, native child windows, HiDPI scaling

## Design questions

❓ **Q1** - **Native windowing in DAW child handles**: Should `syrup-gui-basics` use `baseview`-style raw parent handle embedding (no event-loop takeover) for plugins and `winit` (or native surfaces) for standalone apps?

➡️ Yes — use raw-parent-handle child-view embedding inside DAW plugins (zero event-loop conflict) and top-level native windowing for standalone apps.

---

❓ **Q2** - **Host scaling**: Should a plugin editor use the host's scale factor when given, and the monitor's DPI otherwise?

➡️ Yes. Following the host avoids double scaling.

---

❓ **Q3** - **Window library**: Should windows inside a DAW use the `baseview` crate?

➡️ Yes. It already embeds in Windows, macOS and X11 parents without taking over the event loop. It has no iOS support, so that is a separate ticket.

---

❓ **Q4** - **First picture**: Should a new window draw with the processor at once and change to the graphics card when that is open?

➡️ Yes. The window shows in milliseconds, although a card takes up to a second to open.

---

❓ **Q5** - **Linux window thread**: Should an X11 editor run on its own thread and send its edits to the host on the message thread?

➡️ Yes. X11 hosts give no shared event loop. `EditorLink` hides the difference.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q5: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Checks

- Windows: a native editor ran in the standalone app and inside a VST3 and a CLAP host window. Drag, wheel, keys, text, right click, resize, close and reopen worked. An idle window does not redraw.
- Losing the graphics card while the window was open was forced. The window went on with the processor and then with the card.
- Linux: X11 under WSL, with the processor only. Drag, resize, close, reopen and exit worked.
- Not run: macOS, a Linux graphics card, a real DAW.
