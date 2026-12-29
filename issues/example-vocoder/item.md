---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
related: ['@example-tape-saturator']
labels: [dsp, gui, clap, vst3]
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
- **Presets**: seven, made for this plugin.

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

- 2026-12-29, by the owner: the vocoder gets every feature vocoders have, including harmonies that stay in the scale, such as a third up. This replaces the part of Q4 that left following the pitch of the voice for later.

## Acceptance Criteria

- [x] Speech stays understandable through the default preset.
- [x] The synth plays from MIDI, and a sidechain input can replace it.
- [x] Every control changes the sound, can be automated and is saved with the project.
- [x] With the mix fully dry, the output equals the input after the reported latency.
- [x] The real-time safety checks pass while every control moves.
- [x] The CLAP and VST3 builds pass the same validators as the other examples.
- [x] The window shows live bands, all controls and the presets.
- [x] The synth can follow the pitch of the voice.
- [x] Harmonies count in steps of a scale, so a third up is major or minor as the scale needs.

## Comments

### 2026-12-29T07:29:51Z · @claude

Built as Sweet Talk in examples/plugins/vocoder, with CLAP, VST3 and also AU. Smooth has 24 bands, Vintage 16 and Hard 10; the first bands of the list are used in the smaller modes. Tested with 7.7 s of speech from the macOS voice: band loudness follows the voice with 0.73 to 0.77 in a short-time measure like STOI (noise gives 0.44, the voice itself 1.00); all three modes are as loud as the voice; mix 0 and bypass equal the input exactly with no latency; all 61 controls change the sound; no allocation while they all move; no clicks from 11 kinds of jumps; identical output at any block size; 8 to 192 kHz, mono and stereo; 3% of one core. auval and pluginval at level 10 pass. clap-validator passes except the two preset-discovery tests that hang for every plugin with several presets (its issue 54). The window was tried in a browser with a stand-in host. Open: a person has to say whether the speech is understandable, and it has not run in a DAW.

### 2026-12-29T14:32:41Z · @claude

The owner heard the three modes on 2026-12-29 and said they work. Added since: a pitch tracker (PitchTracker in syrup-dsp), notes from the keys, the voice, both or automatically, 12 keys and 15 scales with tuning and glide, four harmonies from two octaves down to two octaves up, 4 to 24 bands, the range of the bands, separate rise and fall, depth, enhance, spread, freeze, a gate, voice gain, sibilance, which voice band each band follows, the voice itself as carrier, sine and noise waves, pulse width, sub, vibrato, drive and ensemble. That makes 120 controls. Scale changed its meaning: the old Scale is now Rise and Fall. Tested: ten melodies in seven scales give the right harmony notes within 6 cents, also from a singer up to 35 cents off; keys get harmonies as well; every control changes the sound; no clicks from 27 kinds of jumps; no allocation; 3 to 5% of one core, 8% with eight keys and four harmonies. The pitch follows the voice about 30 ms late. auval, pluginval and clap-validator as before. Missing: a scale made of freely chosen notes, finding the key by itself, more than 24 bands. Not tried in a DAW or with a real singer.
