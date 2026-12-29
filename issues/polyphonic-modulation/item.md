---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: processors-and-hosting
labels: [dsp, clap, midi]
parent: sample-accurate-automation-polymod
blocked_by: ['@automation-subblocks', '@mpe-synthesiser', '@clap-export']
closed: 2026-12-28
---

# Add per-voice polyphonic modulation

**TLDR:** Modulates each note on its own.

## Scope

Part of `sample-accurate-automation-polymod`, which holds the full goal and references.

- [x] Modulation offsets that do not change the parameter's stored value
- [x] CLAP polyphonic modulation, MPE expression and MIDI 2.0 per-note controllers

## Design questions

❓ **Q1** - **Combining sources**: Should offsets from several sources add together, with the total clamped to the parameter range?

➡️ Yes. This matches CLAP's model and keeps values valid.

---

❓ **Q2** - **Note end messages**: Should the synth tell the host when each note has gone silent?

➡️ Yes. CLAP hosts otherwise keep modulating a note that no longer sounds.

---

❓ **Q3** - **How offsets reach a voice**: Should modulation for one note come as a list next to the MIDI events, in the units of the parameter?

➡️ Yes. MIDI cannot name a plugin parameter, and the units match CLAP.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:05:32Z · @issuectl

Offsets for all notes and single notes, note expressions as MIDI 2.0 per-note controllers, note ends, and Synth::play. Checked with a CLAP host against values worked out by hand.
