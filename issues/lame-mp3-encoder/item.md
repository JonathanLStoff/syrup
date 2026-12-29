---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@audio-format-traits']
---

# Encode MP3 through an external LAME binary

**TLDR:** Writes MP3 through a separate LAME program.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [ ] `LAMEEncoderAudioFormat` behind `legacy-lame`
- [ ] Clear error when the program is missing

## Design questions

❓ **Q1** - **Finding LAME**: Should the app pass the path to LAME explicitly, with a search of `PATH` only as an opt-in helper?

➡️ Yes. Running whatever `lame` is first on `PATH` is a security risk inside a DAW.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
