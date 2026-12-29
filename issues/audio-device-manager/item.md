---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: audio-devices-midi
labels: [rt-safety]
blocked_by: ['@audio-buffers-channels', '@message-loop']
---

# Build AudioDeviceManager on top of atome

**TLDR:** Lets an app pick, remember and recover its audio device.

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] `AudioDeviceManager`, `AudioIODevice`, `SystemAudioVolume`
- [x] Device change handling and saved settings

## Facts

- `atome` 0.8.21 uses `cpal` 0.18.2 and already has device listing, input, output and an `asio` feature.

## Design questions

❓ **Q1** - **Upstream split with `atome`**: Should ALSA, JACK, Oboe, DirectSound, OpenSL ES, duplex routing, and aggregate clock-drift compensation land directly in `atome` first (with `syrup-audio-devices` wrapping `atome`), while MIDI/UMP/MIDI-CI live in `syrup-audio-devices` & `syrup-midi-ci`?

➡️ Yes — push all audio device I/O, duplex, and clock-drift upgrades upstream into `atome`, and keep MIDI/UMP/MIDI-CI/OSC in `syrup-*`.

---

❓ **Q2** - **Lost device**: When the active device disappears, should SYRUP move to the system default, then return when the device comes back?

➡️ Yes. Audio keeps running and the user's choice is kept.

---

❓ **Q3** - **Where the streams open**: Should the device manager list devices through `atome` but open streams directly with `cpal`, the library that `atome` uses, because the `atome` output is a mixer behind a ring and adds delay?

➡️ Yes. It gives the shortest delay, and the same devices stay visible to both.

---

❓ **Q4** - **ASIO as an opt-in**: Should ASIO stay a feature of `syrup-audio-devices` only, not of the `syrup` crate, because building it needs the Steinberg SDK and LLVM?

➡️ Yes. Nobody should need that SDK by accident.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T18:26:10Z · @claude

Works on Windows: listing, WASAPI playback, recording, duplex between two USB devices without dropouts, a missing device falls back to the default, saved settings. ASIO compiles only. Left: unplug a real device, run on macOS and Linux.
