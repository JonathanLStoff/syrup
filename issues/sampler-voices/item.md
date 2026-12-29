---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: audio-formats-codecs
labels: [dsp, midi]
blocked_by: ['@audio-format-traits', '@mpe-synthesiser', '@sample-interpolators']
---

# Add SamplerSound and SamplerVoice

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [x] Key ranges, root note, attack and release, pitch transposition
- [x] Playback from decoded memory

## Design questions

None: loading strategy for a full sampler is asked in `example-multisampler-dsp`; these classes play buffers they are given.

## Comments

### 2026-12-29T06:47:15Z · @claude

Added syrup_dsp::sampler with SamplerSound and SamplerVoice for Synth. They are in syrup-dsp and not in syrup-audio-formats, because they play decoded memory and need the Voice trait; docs/modules.md says so now. Measured with a test program: pitch from recordings at 44.1, 48 and 96 kHz, key ranges, fades, bends, stereo and mono, stolen voices without a jump, the same sound at every block size, no memory use while playing. Recordings played far above their own pitch can alias.
