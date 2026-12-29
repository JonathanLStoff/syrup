---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-multimode-filter
blocked_by: ['@example-workspace-scaffold', '@tpt-ladder-utilities', '@dsp-oversampling', '@workgroups-playhead']
---

# Build the Analog-Modeled Multimode Filter audio engine

**TLDR:** The sound part of the Analog-Modeled Multimode Filter example plugin.

## Scope

Part of `example-multimode-filter`, which holds the full goal and references.

- [ ] **DSP**: Zero-delay-feedback (ZDF) state-variable & 4-pole ladder filters (LP/HP/BP/Notch), nonlinear resonance saturation, 2x oversampling, built-in tempo-synced LFO + audio-triggered envelope follower modulating cutoff, and MIDI key-tracking.
- [ ] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Self-oscillation safety**: Should resonance allow musical self-oscillation bounded by an internal soft-clipper so extreme settings never blow up to NaN/Inf?

➡️ Yes — permit controlled self-oscillation with soft saturation and `snapToZero` protection.

---

❓ **Q2** - **Filter switching**: Should changing the filter type crossfade briefly to avoid a click?

➡️ Yes. The type can then be automated.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
