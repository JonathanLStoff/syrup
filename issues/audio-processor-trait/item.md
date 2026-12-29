---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [host, rt-safety]
blocked_by: ['@audio-buffers-channels', '@midi-event-buffer']
closed: 2026-12-28
---

# Define the AudioProcessor trait

**TLDR:** The main interface a plugin developer writes against.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [x] Prepare, release, process, bus layouts, latency, tail, bypass, state and presets
- [x] MIDI, MPE and UMP input and output

## Facts

- The offline trait for AudioSuite and ARA is in `audiosuite-processing`.

## Design questions

❓ **Q1** - **Split processor and editor state**: Should the audio-thread part be a separate `Send` object from the controller that the UI and host talk to?

➡️ Yes. The compiler then prevents the UI from touching audio state.

---

❓ **Q2** - **Double precision**: Should `f64` processing be optional, with SYRUP converting for processors that only support `f32`?

➡️ Yes. Most plugins stay simple, and hosts that ask for `f64` still work.

---

❓ **Q3** - **Host threads**: Should `ProcessBlock` offer the host's threads, with a fallback in order on the audio thread?

➡️ Yes. CLAP hosts share their threads, and the code stays the same elsewhere.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:05:31Z · @issuectl

AudioProcessor with prepare, release, reset, latency, tail, layouts, 64-bit blocks, MIDI 1.0/2.0 and MPE, notes that ended, host transport and host threads. Checked through the CLAP, VST3 and AAX validators.
