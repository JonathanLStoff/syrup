---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: audio-devices-midi
labels: [rt-safety]
parent: midi2-ump-plugins-ci
blocked_by: ['@audio-processor-trait', '@rt-lockfree-primitives']
---

# Add audio workgroups, playhead and load measuring

**TLDR:** Host tempo and position, and Apple audio thread groups.

## Scope

Part of `midi2-ump-plugins-ci`, which holds the full goal and references.

- [x] Apple `AudioWorkgroup` joining
- [x] `AudioPlayHead` with transport, tempo and time signature
- [x] `AudioProcessLoadMeasurer` and `ScheduledEventQueue`

## Facts

- `AudioWorkgroup` is Apple-only and needs a Mac to test.

## Design questions

❓ **Q1** - **Missing transport data**: Should playhead fields be `Option`, so a plugin can tell "host did not say" from a default such as 120 BPM?

➡️ Yes. Invented tempo values cause sync bugs that are hard to trace.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T03:10:43Z · @claude

The tempo, position, time signature and loop are already in ProcessBlock::transport, each as an Option. Examples no longer wait for this ticket.

### 2026-12-29T06:55:59Z · @claude

Added to syrup-rt: Workgroup (macOS 11 and iOS 14, looked up while running so older systems still load the plugin), LoadMeasurer and ScheduledEventQueue. ProcessBlock::workgroup gives the workgroup of the host in Audio Units, through the render context observer, and of the audio device in standalone apps. AudioDeviceManager::load now uses LoadMeasurer. Checked on macOS with the built-in speakers: a helper thread joins, cannot join twice, leaves and joins again; an Audio Unit test plugin sees the workgroup come, change and go, and the observer is safe after the plugin closes. Not checked: a DAW, iOS, AUv3. The playhead is ProcessBlock::transport.
