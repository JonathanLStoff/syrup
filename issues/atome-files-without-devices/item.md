---
created: 2026-12-28
updated: 2026-12-28
type: improvement
status: open
priority: normal
---

# Read audio files with atome without linking an audio device library

**TLDR:** Lets programs read audio files without the audio device library.

## Description

atome depends on cpal and ringbuf in every build, so a program that only reads files with the import feature still links ALSA on Linux and needs a newer Rust than its manifest says (ringbuf 0.5 uses let chains, which Rust 1.85 does not have). Put the device parts behind a default feature.

## Design questions

❓ **Q1** - **Device feature**: Should atome get a `device` feature, on by default, that holds everything that needs cpal and ringbuf?

➡️ Yes. Existing users see no change, and file-only users drop ALSA.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
