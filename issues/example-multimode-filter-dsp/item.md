---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-multimode-filter
blocked_by: ['@example-workspace-scaffold', '@tpt-ladder-utilities', '@dsp-oversampling']
---

# Build the Analog-Modeled Multimode Filter audio engine

**TLDR:** The sound part of the Analog-Modeled Multimode Filter example plugin.

## Scope

Part of `example-multimode-filter`, which holds the full goal and references.

- [x] **DSP**: Zero-delay-feedback (ZDF) state-variable & 4-pole ladder filters (LP/HP/BP/Notch), nonlinear resonance saturation, 2x oversampling, built-in tempo-synced LFO + audio-triggered envelope follower modulating cutoff, and MIDI key-tracking.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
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

## Comments

### 2026-12-29T06:44:23Z · @claude

Built as examples/plugins/multimode-filter with the generic editor. LadderFilter in syrup-dsp has a new tick_mode for high-pass, band-pass and notch. Measured with a test program: 24 and 12 dB slopes, notches below -100 dB, self-oscillation in tune within 0.2% from 60 to 8000 Hz and bounded, key tracking in tune, the same sound at every block size, switches without clicks, no memory use while processing. macOS: clap-validator, pluginval level 10 and auval pass, and it builds as AAX. Known: a MIDI note moves the cutoff at the start of its block, not at its exact sample. Not tried in a DAW.
