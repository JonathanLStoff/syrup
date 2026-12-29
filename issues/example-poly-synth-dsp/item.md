---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-poly-synth
blocked_by: ['@example-workspace-scaffold', '@mpe-synthesiser', '@tpt-ladder-utilities', '@dsp-oscillators-phaser', '@dsp-dynamics-delay', '@polyphonic-modulation']
---

# Build the Polyphonic MPE Subtractive Synth audio engine

**TLDR:** The sound part of the Polyphonic MPE Subtractive Synth example plugin.

## Scope

Part of `example-poly-synth`, which holds the full goal and references.

- [x] **DSP**: Up to 16-voice polyphonic synth built on `syrup-audio-basics` `Synthesiser` / `MPESynthesiser`: dual band-limited oscillators (`Oscillator` saw/square/triangle/sine + sub/noise), ZDF SVF filter, dual ADSR envelopes (amp + filter/mod), 2 LFOs, per-note MPE pitch-bend/slide/pressure + MIDI 2.0 UMP support, and built-in chorus/delay FX tail.
- [ ] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Polyphonic modulation in CLAP**: Should the synth wire per-voice filter cutoff and pitch directly to CLAP polyphonic modulation in addition to MPE and MIDI 2.0 per-note controllers?

➡️ Yes — support CLAP polyphonic modulation alongside MPE and MIDI 2.0 UMP so all modern expressive note protocols work out of the box.

---

❓ **Q2** - **Modulation routing**: Should modulation use a fixed set of routes with depth knobs, not a free matrix?

➡️ Yes. The example stays readable.

---

❓ **Q3** - **MPE switch**: Should MPE be off at first, with a switch, while controllers can also turn it on themselves?

➡️ Yes. Ordinary keyboards then work without setup.

---

❓ **Q4** - **Echo time**: Should the echo always follow the song tempo, with note lengths instead of milliseconds?

➡️ Yes. It keeps the synth simple. The delay example has free times.

---

❓ **Q5** - **Touch**: Should finger pressure and slide move the filter together, with one depth knob?

➡️ Yes. One knob is enough for an example.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q5: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T03:14:43Z · @claude

The engine is built and measured with a test program: tuning, MPE bends, MIDI 2.0 bends for one note, CLAP modulation for one note, voice stealing, and 30 seconds of 16 voices in 1 second. No memory use while playing. Known: a note that starts in the middle of a block joins the LFOs up to one block late, so sounds at different block sizes differ by about -30 dB. Left: the validators, saving and restoring in each format, and a real DAW.
