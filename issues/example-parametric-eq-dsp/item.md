---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-parametric-eq
blocked_by: ['@example-workspace-scaffold', '@dsp-filters', '@fft-backends']
---

# Build the Multi-Band Parametric EQ audio engine

**TLDR:** The sound part of the Multi-Band Parametric EQ example plugin.

## Scope

Part of `example-parametric-eq`, which holds the full goal and references.

- [x] **DSP**: 8 independent biquad/SVF bands (bell, low/high shelf, low/high cut 6–48 dB/oct, notch), stereo or Mid/Side per-band placement, output trim, and pre/post real-time FFT spectrum analysis via `syrup-dsp`.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Phase mode**: Should the EQ be minimum phase only, with no linear-phase mode?

➡️ Yes. It keeps zero latency and a clear example.

---

❓ **Q2** - **Cut filters**: Should the low and high cuts always be Butterworth filters, without a Q control?

➡️ Yes. They stay flat up to the cut at every slope.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T02:39:57Z · @claude

Built and measured with a test program: slopes from 6 to 48 dB per octave, mid and side apart, no clicks on changes, the same sound at every block size. The CLAP, VST3 and AAX validators pass. Not run in a real DAW yet.
