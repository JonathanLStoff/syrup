---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: low
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@audio-format-traits']
---

# Encode MP3 through an external LAME binary

**TLDR:** Writes MP3 through a separate LAME program.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] `LAMEEncoderAudioFormat` behind `legacy-lame`
- [x] Clear error when the program is missing

## Design questions

❓ **Q1** - **Finding LAME**: Should the app pass the path to LAME explicitly, with a search of `PATH` only as an opt-in helper?

➡️ Yes. Running whatever `lame` is first on `PATH` is a security risk inside a DAW.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T07:22:29Z · @claude

LameFormat (feature legacy-lame, formats-legacy-lame in syrup) runs LAME from a full path that the app gives; LameFormat::search is the opt-in helper for PATH. Tested with LAME from Homebrew on macOS: mono and stereo at five of the nine rates come back with their exact length and level, ffprobe reads them, clear errors for a missing or failing program, no temporary folder or process left after an early drop. Windows compiles only.
