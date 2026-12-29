---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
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
- [x] Lossless translation at the CLAP, VST3, AU, AUv3 and LV2 boundaries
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

## Comments

### 2026-12-29T07:10:45Z · @claude

Translation at the CLAP, VST3, AU and LV2 boundaries is done; only AUv3 is open, because there is no AUv3 export yet (auv3-export). Fixed: CLAP output cut MIDI 2.0 controllers to 7 bits and VST3 input cut controllers and key pressure to 7 bits; VST3 output dropped per-note expressions; Audio Units had no MIDI 2.0. An echo plugin driven through the real entry points returned every CLAP note, expression and MIDI 2.0 packet, every VST3 note, expression and key pressure (largest difference 1e-9), and all 8 packets of an AU MIDIEventList bit for bit; a host that asks for MIDI 1.0 gets MIDI 1.0, and the older AU MIDI callback still works. Limits of the formats: VST3 output controllers have 7 bits, LV2 has only MIDI 1.0. macOS cannot clear the event list callback of an Audio Unit: it answers -4 and crashes in its own router if the host renders afterwards. Not tried: a DAW, and LV2 after this change (its code did not change).

### 2026-12-29T19:18:03Z · @claude

AUv3 now exists and passes MIDI through the same code as the checked Audio Unit: AUAudioUnitV2Bridge calls the same event_list in au/instance.rs. That follows from the code; AUv3 itself was not driven with MIDI 2.0 events.
