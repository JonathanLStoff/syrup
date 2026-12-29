---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: audio-devices-midi
labels: [midi, rt-safety, clap, vst3, au]
---

# MIDI 2.0 UMP inside plugins, MIDI-CI Process Inquiry, and AudioWorkgroup coordination

## Goal

Support **MIDI 2.0 Universal MIDI Packets (UMP)** not only in standalone hardware I/O, but natively **inside plugin `process_block` callbacks**, along with complete **MIDI-CI** (including Process Inquiry), hardware disconnection events, and OS audio workgroup scheduling.

## Scope

- **In-Plugin UMP Routing**:
  - Unified MIDI 1.0 / MPE / MIDI 2.0 UMP event buffer inside `AudioProcessor::process_block` with lossless translation when hosting or exporting across CLAP, VST3, AU, AUv3, and LV2.
- **Complete MIDI-CI (`syrup-midi-ci`)**:
  - Discovery (MUID), Profile Configuration (`ProfileDelegate`), Property Exchange (`PropertyDelegate`), **and Process Inquiry** (closing the gap left by partial MIDI-CI stacks).
- **Device & Real-Time Thread Coordination**:
  - UMP endpoints, sessions, and hot-plug `DisconnectionListener` callbacks across CoreMIDI, ALSA, WinMM, WinRT MIDI/BLE, and Windows MIDI Services 2.0.
  - Apple `AudioWorkgroup` thread joining, `AudioPlayHead` transport/tempo/time-signature reporting, `AudioProcessLoadMeasurer`, and `ScheduledEventQueue`.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `midi-event-buffer`: Build the unified MIDI event buffer for process_block
- `midi-ci-protocol`: Implement MIDI-CI in syrup-midi-ci
- `ump-endpoints-hotplug`: Add UMP endpoints, sessions and hot-plug events
- `workgroups-playhead`: Add audio workgroups, playhead and load measuring
