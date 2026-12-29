---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: high
epic: audio-devices-midi
labels: [midi, rt-safety, clap, vst3, au]
parent: midi2-ump-plugins-ci
blocked_by: ['@midi-messages', '@rt-lockfree-primitives']
---

# Build the unified MIDI event buffer for process_block

**TLDR:** Holds the MIDI events a plugin receives and sends.

## Scope

Part of `midi2-ump-plugins-ci`, which holds the full goal and references.

- [x] Sample-stamped MIDI 1.0, MPE and UMP events
- [ ] Lossless translation at the CLAP, VST3, AU, AUv3 and LV2 boundaries
- [x] No allocation while processing

## Design questions

❓ **Q1** - **Internal plugin event representation**: Should `AudioProcessor` receive a unified `MidiEventBuffer` storing native UMP words internally (with zero-cost MIDI 1.0 view adapters for legacy processors)?

➡️ Yes — store UMP natively inside `MidiEventBuffer` with zero-allocation MIDI 1.0 compatibility adapters so MIDI 2.0 precision is never truncated.

---

❓ **Q2** - **Buffer overflow**: When a block holds more events than reserved, should the buffer drop the excess and set an overflow flag the plugin can read?

➡️ Yes. Growing the buffer would allocate on the audio thread.

---

❓ **Q3** - **Note expressions**: Should note expressions from CLAP and VST3 arrive as MIDI 2.0 per-note controllers?

➡️ Yes. A plugin then has one code path for every format.

---

❓ **Q4** - **System exclusive**: Should system exclusive messages travel as MIDI 2.0 packets of six bytes, with a collector that joins them?

➡️ Yes. Events keep a fixed size, so nothing allocates on the audio thread.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
