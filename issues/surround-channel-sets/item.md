---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: dsp-engine-convolution
labels: [dsp]
parent: spatial-audio-advanced-dsp
blocked_by: ['@audio-buffers-channels']
---

# Add surround, Atmos and Ambisonics channel layouts

**TLDR:** Surround, Atmos and Ambisonics layouts.

## Scope

Part of `spatial-audio-advanced-dsp`, which holds the full goal and references.

- [x] LCR, LRS, LCRS, Quad, Pentagonal, Hexagonal, Octagonal, 5.0/5.1, 6.0/6.1 Cine and Music, 7.0/7.1 DTS and SDDS
- [x] `5.0.2` through `9.1.6`
- [x] Discrete channels and 0th to 7th order Ambisonics (64 channels, ACN/SN3D)
- [x] Channel order mapping for each plugin format

## Design questions

❓ **Q1** - **Internal order**: Should SYRUP use one fixed internal channel order and convert at each format boundary?

➡️ Yes. Plugin code then sees the same order in every DAW.

---

❓ **Q2** - **The internal order**: Which order do plugins see?

➡️ The order of VST3 and CLAP: left, right, centre, LFE, surrounds, then height speakers. Only AAX, which uses film order, has to be converted.

---

❓ **Q3** - **Rear speakers in 7.1**: Are the plain surround speakers in 7.1 the side or the rear pair?

➡️ The rear pair, as in VST3 and CLAP. The side pair has its own names.

---

❓ **Q4** - **Wide speakers in CLAP**: CLAP has no wide speakers. What does a 9.1.6 plugin report there?

➡️ A port with 16 channels and no speaker map. The channel order stays the same.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T17:09:20Z · @claude

All 34 AAX layouts match Avid's header in number and channel order. Test plugins with 5.1, 7.1.4 and third-order Ambisonics pass the CLAP, VST3 and AAX validators. No DAW has played surround through them.
