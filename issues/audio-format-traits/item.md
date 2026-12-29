---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@audio-buffers-channels', '@core-foundation']
closed: 2026-12-28
---

# Define the audio format reader, writer and manager

**TLDR:** One common way to read and write every audio file type.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] `AudioFormat`, `AudioFormatReader`, `AudioFormatWriter`, `AudioFormatManager`
- [x] Reading through `atome`'s Symphonia import, with MP3 on by default
- [x] Metadata access

## Facts

- `atome`'s `import` covers WAV, AIFF, CAF, MP3, Vorbis, FLAC and ALAC, with Opus behind `import-opus`.

## Design questions

❓ **Q1** - **Format detection**: Should the manager identify files by content first and use the extension only as a hint?

➡️ Yes. Wrong extensions are common in sample libraries.

---

❓ **Q2** - **Rust version**: Should `syrup-audio-formats` require Rust 1.97 while the plugin crates stay on 1.85?

➡️ Yes. `ringbuf` 0.5 (through `atome`) and `lofty` do not build on 1.85, and 1.97 is the latest stable minus 2, which is the policy in ADR-0001.

---

❓ **Q3** - **Damaged files**: Should a panic inside a decoder become an error, because the WAV parser that atome uses panics on some damaged files?

➡️ Yes. A damaged file must never close the host.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T17:48:16Z · @issuectl

crates/syrup-audio-formats: AudioFormat, AudioFormatReader, AudioFormatWriter, AudioFormatManager, tags, cover art, sample loops, speaker layouts. 66 files read back correctly, ffmpeg agrees, and 31,000 damaged files caused no panic.
