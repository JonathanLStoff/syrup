---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
related: ['@example-tape-saturator']
labels: [dsp,gui,clap,vst3]
---

# Build a vocoder example plugin modelled on iZotope VocalSynth

## Goal

Create `examples/plugins/vocoder`: a plugin that makes a synth talk with your voice. It does the job of the Vocoder module in iZotope VocalSynth 2.

Requested by the owner on 2026-12-28: "build a sample plugin that is a copy of a good isotope plugin", then "I want to pick the plugin. Probably vocoder."

## Facts

- A vocoder splits two sounds into matching frequency bands: the voice and a synth. The loudness of each voice band sets the loudness of the same synth band.
- The VocalSynth 2 module has three modes (Smooth, Vintage, Hard) that change the number of bands, plus Shift, Scale and Level. Its advanced view sets volume and pan for each band and edits the synth. The number of bands in each mode was not found in the manual.
- The synth can follow the pitch of the voice (Auto), be played from MIDI, or be replaced by a sidechain input.
- Source: https://s3.amazonaws.com/izotopedownloads/docs/vocalsynth2/en/print/index.html
- `syrup-dsp` has state variable filters (`svf.rs`), level followers (`Ballistics`), oscillators, wavetables and a polyphonic `Synth`. The compressor example already reads a sidechain input.
- No Syrup example is a vocoder. `pitch-time-stretch` and `spatial-audio-advanced-dsp` mention one.

## Scope

- **Sound**: matching filter banks for voice and synth, a level follower for each band, three modes, Shift, Scale (how fast the bands follow the voice), volume and pan for each band, level and dry/wet mix.
- **Real-time rules**: no allocation or locks on the audio thread, and smoothed controls.
- **Window**: `@syrup/ui` controls and a live row of bars, one for each band, that move with the voice and can be dragged to set volume or pan.
- **Presets**: five, made for this plugin.

## Design questions

❓ **Q1** - **Which plugin to copy**: is the vocoder the final pick, or another iZotope plugin?

➡️ The vocoder.

---

❓ **Q2** - **How much of VocalSynth**: only the Vocoder module, or the other voice modules too (Biovox, Compuvox, Talkbox, Polyvox)?

➡️ Only the Vocoder module.

---

❓ **Q3** - **How close the copy is**: match what it does with our own name, window, sound code and presets, or also match its look?

➡️ Match what it does only. Use no iZotope names, artwork, presets or code, and do not decompile it. Comparing by ear and with test signals is fine.

---

❓ **Q4** - **What plays the synth sound**: MIDI notes, the pitch of the voice, a sidechain input, or all three?

➡️ A built-in synth played from MIDI, and a sidechain input. Following the pitch of the voice comes later in its own ticket, because it needs a pitch detector.

---

❓ **Q5** - **Name**: what is it called?

➡️ "Sweet Talk" in the window, `vocoder` for the folder.

---

❓ **Q6** - **Formats**: which ones first?

➡️ CLAP and VST3.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer.
- 2026-12-28, Q4: yes, the recommended answer.
- 2026-12-28, Q5: yes, the recommended answer.
- 2026-12-28, Q6: yes, the recommended answer.

## Acceptance Criteria

- [ ] Speech stays understandable through the default preset.
- [ ] The synth plays from MIDI, and a sidechain input can replace it.
- [ ] Every control changes the sound, can be automated and is saved with the project.
- [ ] With the mix fully dry, the output equals the input after the reported latency.
- [ ] The real-time safety checks pass while every control moves.
- [ ] The CLAP and VST3 builds pass the same validators as the other examples.
- [ ] The window shows live bands, all controls and the presets.
