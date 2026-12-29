---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-multisampler
blocked_by: ['@example-workspace-scaffold', '@sampler-voices', '@binary-asset-embedding', '@tpt-ladder-utilities']
---

# Build the Multi-Sample Instrument Sampler audio engine

**TLDR:** The sound part of the Multi-Sample Instrument Sampler example plugin.

## Scope

Part of `example-multisampler`, which holds the full goal and references.

- [ ] **DSP**: Polyphonic sampler built on `SamplerSound` / `SamplerVoice` and `syrup-audio-formats`, supporting WAV/FLAC/AIFF/OGG/MP3 sample loading, keyzone & velocity-layer mapping, loop start/end with crossfade, high-quality `WindowedSincInterpolator` pitch transposition, amp/filter ADSR, and embedded default sample set via `BinaryData`.
- [ ] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Sample memory loading strategy**: Should samples load into pre-decoded RAM buffers on a background thread (swapped atomically into voices) rather than disk streaming for this example?

➡️ Yes — background-thread RAM loading with atomic voice-table swap keeps the example clean and strictly RT-safe.

---

❓ **Q2** - **Samples in sessions**: Should a saved session store sample paths plus a content hash, not the audio itself?

➡️ Yes. Projects stay small, and moved files can be found again.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
