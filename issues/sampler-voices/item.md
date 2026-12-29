---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: audio-formats-codecs
labels: [dsp, midi]
blocked_by: ['@audio-format-traits', '@mpe-synthesiser', '@sample-interpolators']
---

# Add SamplerSound and SamplerVoice

## Scope

Part of `audio-formats-codecs`, which holds the full goal and references.

- [ ] Key ranges, root note, attack and release, pitch transposition
- [ ] Playback from decoded memory

## Design questions

None: loading strategy for a full sampler is asked in `example-multisampler-dsp`; these classes play buffers they are given.
