---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: plugin-format-wrappers
labels: [gui, midi]
blocked_by: ['@export-macro-descriptor', '@audio-device-manager', '@midi-device-io', '@processor-editors']
---

# Run plugins as standalone apps

**TLDR:** Runs a plugin as its own app.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [x] `StandaloneFilterWindow` and `StandalonePluginHolder`
- [x] Audio and MIDI settings, saved state
- [x] Native GUI here; the Tauri shell is in `tauri-standalone-shell`

## Design questions

❓ **Q1** - **Input feedback**: Should audio input start muted, with a visible notice, when input and output could feed back?

➡️ Yes. A laptop microphone and speakers can howl at first launch.

---

❓ **Q2** - **Window library**: Should standalone windows use `winit` for the window and `muda` for the menu, the same parts Tauri builds on?

➡️ Yes. Both are small and run without a full Tauri setup.

---

❓ **Q3** - **Settings on Linux**: Should the settings on Linux open from a right click on a control or with `--settings`, because menus there need a GTK window?

➡️ Yes. A GTK window can come with the Tauri shell.

---

❓ **Q4** - **Apps on request**: Should `cargo syrup bundle` make the app only when `--format standalone` asks for it?

➡️ Yes. Most builds are for a DAW and stay faster.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T18:26:10Z · @claude

Runs on Windows with menu, settings window, saved state. Compiles for macOS and Linux. Left: run there.
