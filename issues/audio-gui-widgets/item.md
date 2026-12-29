---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: gui-widgets-animation
labels: [gui, midi]
blocked_by: ['@basic-widgets', '@audio-device-manager', '@audio-format-traits']
closed: 2026-12-28
---

# Add the audio device selector, keyboard and app components

**TLDR:** Device selector, piano keyboard and the root component of an audio app.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] Audio device selector component
- [x] MIDI keyboard and `MPEKeyboardComponent`
- [x] `AudioAppComponent`

## Facts

- Meters, waveforms and thumbnails are in `native-visualizers`.

## Design questions

❓ **Q1** - **Place of the device selector**: Should the device selector and the app root live in `syrup-audio-utils` behind a `gui` feature?

➡️ Yes. That crate already knows devices, and plugins do not pay for it.

---

❓ **Q2** - **Expressive keyboard**: Should one `Keyboard` widget cover both the plain and the expressive (MPE) keyboard, and send MIDI 2.0 per-note messages?

➡️ Yes. The synthesizer reads per-note messages, and one widget is easier to learn.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T22:16:01Z · @issuectl

DeviceSelector, AudioApp and AppWindow, Keyboard with expressive mode, EditorLink::play. Checked in a real window on Windows; the app window was only compiled on macOS and Linux.
