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

# Read and burn audio CDs behind legacy-cd

**TLDR:** Reads and burns audio CDs.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [ ] `AudioCDReader` and `AudioCDBurner`

## Facts

- Testing needs a physical CD drive on each desktop OS.

## Design questions

❓ **Q1** - **Legacy Audio CD backend scope (`legacy-cd`)**: Should `AudioCDReader` / `AudioCDBurner` target native OS optical APIs on Windows (IMAPI2/IOCTL), macOS (DiskArbitration/IOKit), and Linux (`cdparanoia`/SCSI), returning an explicit unsupported-platform error on iOS/Android?

➡️ Yes — implement native desktop optical APIs behind `legacy-cd` and return a clear `UnsupportedPlatform` error on mobile targets.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
