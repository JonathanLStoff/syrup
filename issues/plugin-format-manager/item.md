---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: high
epic: processors-and-hosting
labels: [host, vst3, au]
blocked_by: ['@audio-processor-trait', '@parameters-state', '@host-au-instances']
---

# Host VST3, AU and AUv3 through atome

**TLDR:** Loads VST3 and AU plugins through atome.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [ ] `AudioPluginInstance` and `AudioPluginFormatManager`
- [ ] Parameters, state, editor windows and latency

## Facts

- `atome` 0.8.21 hosts VST3 (`vst3_host.rs`), AU and AUv3 (`au_host.rs`). Its audio calls use interleaved `f32`.

## Design questions

❓ **Q1** - **Improve atome in place**: Should missing features, such as separate channel buffers and MIDI, be added to `atome` instead of a second host layer in SYRUP?

➡️ Yes. ADR-0001 puts shared host work in `atome`.

---

❓ **Q2** - **Two halves**: Should an opened plugin come as a main-thread half and an audio-thread half?

➡️ Yes. The compiler then stops an editor call on the audio thread, and the audio half never locks or allocates.

---

❓ **Q3** - **Telling the host about new data**: Should `EditorHost::state_changed` tell the host that a plugin has new data besides parameters?

➡️ Yes. Without it a DAW can close a project without asking to save a drawn curve.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T20:15:36Z · @claude

VST3 and CLAP work through atome 0.8.23: parameters, state, editors, latency, side-chains, notes. AU is host-au-instances and needs a Mac to check.
