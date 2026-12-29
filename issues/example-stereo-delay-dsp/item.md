---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-stereo-delay
blocked_by: ['@example-workspace-scaffold', '@dsp-dynamics-delay', '@dsp-filters', '@workgroups-playhead']
---

# Build the Stereo Tape & Ping-Pong Delay audio engine

**TLDR:** The sound part of the Stereo Tape & Ping-Pong Delay example plugin.

## Scope

Part of `example-stereo-delay`, which holds the full goal and references.

- [ ] **DSP**: Dual interpolated delay lines (fractional delay via `syrup-audio-basics` interpolators), host-tempo sync (note divisions + dotted/triplet) or free ms mode, stereo/ping-pong routing, tape saturation & wow/flutter modulation in the feedback path, HP/LP feedback filters, and input-driven ducking.
- [ ] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Delay-time modulation behavior**: Should changing delay time smoothly slew the read head (classic tape pitch-shift effect) with a toggle for clickless crossfaded jumps?

➡️ Yes — smooth tape pitch-slew by default with a toggle for clean crossfaded time changes.

---

❓ **Q2** - **Feedback above 100%**: Should feedback go up to 110%, held safe by the tape saturation?

➡️ Yes. Runaway echoes are a core tape sound.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
