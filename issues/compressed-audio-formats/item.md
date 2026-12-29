---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@wav-aiff-formats']
closed: 2026-12-28
---

# Write FLAC, Ogg Vorbis and Opus files

**TLDR:** Writes FLAC, Ogg Vorbis and Opus files.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] FLAC through `atome::export`
- [x] Ogg Vorbis read and write
- [x] Opus read and write up to 8 channels, writing opt-in

## Facts

- No pure-Rust Vorbis or Opus encoder is in `atome` today. `import-opus` already builds the C library libopus from source.

## Design questions

❓ **Q1** - **C encoders**: Should Vorbis and Opus writing use the reference C libraries behind opt-in features, keeping default builds C-free?

➡️ Yes. The reference encoders give the best quality, and only users who write these formats need a C compiler.

---

❓ **Q2** - **Opus decoder**: Should SYRUP decode Opus with its own Ogg reader and libopus, not with `import-opus`, which stops at two channels?

➡️ Yes. It reads up to 7.1 and needs no newer Rust.

---

❓ **Q3** - **Opus sample rates**: Should writing Opus fail with a clear message for rates that Opus does not have, such as 44.1 kHz?

➡️ Yes. Resampling changes the sound, so the caller decides how to do it.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T17:48:17Z · @issuectl

FLAC through atome, Vorbis and Opus behind opt-in features, mono to 7.1. Checked in both directions against ffmpeg.
