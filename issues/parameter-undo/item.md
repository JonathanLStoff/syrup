---
created: 2026-12-29
updated: 2026-12-29
type: feature
status: open
priority: normal
epic: processors-and-hosting
labels: [gui, host]
---

# Add undo and redo for parameters to every plugin window

## Description

**TLDR:** Undo and redo for a plugin's knobs, inside the plugin, in every SYRUP plugin.

## Why

JUCE plugins can have undo: a plugin gives a `juce::UndoManager` to its `AudioProcessorValueTreeState`. It is optional, and it works inside the plugin. A host does not see it and cannot call it. SYRUP has the same parts, but no plugin joins them.

## Facts

- `UndoManager` is in `crates/syrup-data-structures/src/undo.rs` (ticket `undo-manager`, done).
- `ParamTree` (`crates/syrup-audio-processors-headless/src/param_tree.rs`, ticket `parameters-state`, done) copies parameters to a `Tree`, so an `UndoManager` can follow them. `docs/parameters-and-notes.md`, "Undo for parameters", describes it.
- Nothing in `crates/` or `examples/` uses `ParamTree` outside its own file.
- Undo that exists now: loading a preset (`PresetManager::undo`), and the curve of the Waveshaper Crusher, with its own Undo and Redo buttons and Cmd/Ctrl+Z.
- Controls already send `ParamEdit::Begin`, `Change` and `End`, so the start and end of a knob change are known.
- `ParamTree::refresh` writes changes from the host into the same tree, and `UndoManager` records every change of its tree while it is not undoing. Joined as they are, automation would become undo steps.

## Scope

- [ ] A knob, switch or menu change in the plugin's window can be undone and redone
- [ ] One change, from `Begin` to `End`, is one step
- [ ] Automation and state loaded by the host add no steps
- [ ] An undo goes to the host as a normal parameter change, so the host can record it
- [ ] Works in native and web interfaces
- [ ] The example plugins have it, and `docs/parameters-and-notes.md` describes it

## Related

OrbitX has its own undo for plugin settings: `undo-external-plugin` in the OrbitX tracker, ADR-0191 there. In an open plugin window on macOS it takes Cmd+Z only when the plugin does not.

## Design questions

❓ **Q1** - **On by default**: (a) every SYRUP plugin window has parameter undo unless the plugin turns it off; (b) a plugin turns it on, as in JUCE.

➡️ (a). Plugin authors get it with no work, and one setting turns it off.

---

❓ **Q2** - **One history or several**: Should knob changes, preset loads and a plugin's own data (such as the Waveshaper curve) share one history, so that Undo always takes back the last thing done?

➡️ Yes. Two histories in one window make Undo hard to predict.

---

❓ **Q3** - **Cmd/Ctrl+Z**: The plugin window could take these keys from the host. (a) Take them only while there is a step to undo or redo, and pass them on otherwise; (b) always take them; (c) never take them, and only show buttons.

➡️ (a). It works in the plugin's window, and the host's own undo still works when the plugin has nothing to undo.

---

❓ **Q4** - **After the window closes**: Should the history stay until the plugin is removed, or be cleared when its window closes?

➡️ Keep it until the plugin is removed. It is not saved in the session. The size limit of `undo-manager` applies.

---

❓ **Q5** - **State loaded by the host**: When the host loads a session or a preset, or its own undo sends old settings, should the plugin's history be cleared?

➡️ Yes. Steps from before the load would bring back values that no longer belong to the sound.
