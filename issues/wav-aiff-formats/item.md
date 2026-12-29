---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: audio-formats-codecs
labels: [dsp]
blocked_by: ['@audio-format-traits']
---

# Write WAV and AIFF files

**TLDR:** Writes WAV and AIFF files.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] 16, 24 and 32-bit integer plus 32-bit float WAV
- [x] AIFF writing

## Facts

- `atome::export` currently writes FLAC only (`src/export/flac.rs`).

## Design questions

❓ **Q1** - **Upstream audio writers into `atome`**: `atome` currently exports FLAC only. Should WAV, AIFF, Ogg Vorbis, and Opus writers be added upstream to `atome::export` so both `atome` and `syrup-audio-formats` share one tested codec layer?

➡️ Yes — add WAV, AIFF, Ogg Vorbis, and Opus writers upstream in `atome::export`, and wrap them in `syrup-audio-formats`'s `AudioFormatWriter` trait.

---

❓ **Q2** - **Files over 4 GB**: Should WAV writing switch to RF64 automatically when a file passes 4 GB?

➡️ Yes. Long multichannel recordings would otherwise be corrupted.

---

❓ **Q3** - **Where the writers live now**: Should the writers start in `syrup-audio-formats` and move to `atome::export` later, which `atome-audio-writers` tracks?

➡️ Yes. It gives SYRUP the writers now, and a new atome release needs the owner.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T17:48:17Z · @claude

Working in syrup-audio-formats, RF64 included. Stays in testing because the accepted answer puts the writers in atome (see atome-audio-writers).
