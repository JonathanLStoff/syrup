---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: audio-formats-codecs
labels: [dsp, rt-safety]
blocked_by: ['@audio-format-traits', '@audio-device-manager', '@audio-processor-trait']
closed: 2026-12-28
---

# Add transport and player classes

**TLDR:** Plays files and processors with play, stop and seek.

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] `AudioSourcePlayer`, `AudioTransportSource`, `AudioProcessorPlayer`, `SoundPlayer`
- [x] Background read-ahead for file playback

## Facts

- `atome`'s output mixer and `scheduler.rs` already give sample-accurate scheduling.

## Design questions

❓ **Q1** - **Read-ahead underrun**: When the disk falls behind, should playback output silence and count the underrun, instead of waiting?

➡️ Yes. The audio thread must never wait for the disk.

---

❓ **Q2** - **One mixer for all sources**: Should one `SoundPlayer` mix files, sounds and custom sources, instead of a separate player class for each?

➡️ Yes. There is less to learn, and every source works together.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:32:17Z · @issuectl

syrup-audio-utils: Transport (play, stop, seek, gapless repeat, read-ahead thread, dropout count), SoundPlayer, BufferSource. ProcessorPlayer in syrup-audio-plugin-client. Checked frame by frame and on a real device.
