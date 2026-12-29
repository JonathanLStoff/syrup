---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: in-progress
priority: normal
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@audio-format-traits']
---

# Read and write AAC through the operating system

**TLDR:** AAC and other files through the operating system.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] `CoreAudioFormat` for CAF and AAC on macOS and iOS
- [ ] `WindowsMediaAudioFormat` through Media Foundation
- [ ] Android MediaCodec for M4A and AAC

## Facts

- `atome` already decodes AAC through the OS (`src/import/aac.rs`). ADR-0001 forbids bundling a patent-pooled codec.

## Design questions

❓ **Q1** - **Linux AAC**: Should AAC on Linux return a clear unsupported error unless GStreamer is present?

➡️ Yes. ADR-0001 leaves AAC to the OS, and GStreamer is the closest Linux equivalent.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T07:20:43Z · @claude

CoreAudioFormat reads and writes M4A, ADTS and CAF through AudioToolbox on macOS and iOS, and AudioFormatManager tries it first. Tested on macOS 27.2: exact lengths and speaker order for mono to 5.1 at 8 to 48 kHz; CAF in four sample kinds, also read by the other decoder; HE-AAC, Apple Lossless, IMA4 and big-endian files from afconvert; exact seeking; targets with other data in front; full disks and panicking targets return an error; 4200 damaged files without a crash. Apple's encoder drops a 60 Hz LFE at 8 kHz and refuses rates above 48 kHz; afconvert gives the same LFE result. An M4A without any audio cannot be read again, by Apple's tools either. Open: Media Foundation and MediaCodec need a Windows and an Android machine. Not run on iOS, only compiled.
