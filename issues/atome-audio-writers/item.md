---
created: 2026-12-28
updated: 2026-12-28
type: improvement
status: open
priority: low
---

# Move the WAV, AIFF, Vorbis and Opus writers into atome

**TLDR:** Moves the audio file writers from SYRUP into atome.

## Description

The accepted answer for wav-aiff-formats puts the writers in atome::export and wraps them here. They live in crates/syrup-audio-formats today (output.rs, wave.rs, aiff.rs, vorbis.rs, opus.rs), because a new atome release goes to crates.io and cannot be taken back. Move them upstream and wrap them.

## Design questions

❓ **Q1** - **When to release**: Should this wait until the owner confirms the next atome release?

➡️ Yes. A release on crates.io cannot be removed, and SYRUP does not need the move to work.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
