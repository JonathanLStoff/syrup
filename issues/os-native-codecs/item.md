---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@audio-format-traits']
---

# Read and write AAC through the operating system

**TLDR:** AAC and other files through the operating system.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [ ] `CoreAudioFormat` for CAF and AAC on macOS and iOS
- [ ] `WindowsMediaAudioFormat` through Media Foundation
- [ ] Android MediaCodec for M4A and AAC

## Facts

- `atome` already decodes AAC through the OS (`src/import/aac.rs`). ADR-0001 forbids bundling a patent-pooled codec.

## Design questions

❓ **Q1** - **Linux AAC**: Should AAC on Linux return a clear unsupported error unless GStreamer is present?

➡️ Yes. ADR-0001 leaves AAC to the OS, and GStreamer is the closest Linux equivalent.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
