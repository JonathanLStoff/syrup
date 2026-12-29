---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: example-plugins-showcase
labels: [dsp, rt-safety]
parent: example-waveshaper-crusher
blocked_by: ['@example-workspace-scaffold', '@dsp-oscillators-phaser', '@sample-interpolators', '@value-tree']
---

# Build the Custom Waveshaper & Bitcrusher audio engine

**TLDR:** The sound part of the Custom Waveshaper & Bitcrusher example plugin.

## Scope

Part of `example-waveshaper-crusher`, which holds the full goal and references.

- [x] **DSP**: Editable breakpoint waveshaper transfer curve (serialized in `ValueTree` with undo/redo!), bit-depth quantizer (1–24 bit with optional dither), sample-rate decimator (`ZeroOrderHoldInterpolator` + optional anti-aliasing filter), foldback distortion, and mix.
- [x] State save and restore, smoothed parameters, and no allocation or locks while processing
- [ ] Runs in a DAW with the generic editor

## Design questions

❓ **Q1** - **Curve updates**: Should an edited curve be built into a lookup table off the audio thread and swapped in?

➡️ Yes. Dragging points then never causes a dropout.

---

❓ **Q2** - **Aliasing**: Should the plugin run without oversampling, so that the rate reducer and the bit crusher keep their raw sound?

➡️ Yes. The tape example shows oversampling.

---

❓ **Q3** - **One bit**: Should 1 bit give the three levels -1, 0 and 1, so that silence stays silent?

➡️ Yes. Two levels would turn silence into a constant offset.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T22:56:12Z · @issuectl

Drawn curve, foldback, 1 to 24 bits with dither, and a rate reducer with an optional filter. Quantizing noise matches theory within 1 dB. clap-validator, pluginval level 10 and the AAX validator pass, no memory use while processing, the same sound at every block size. Not tried in a real DAW.

## Reopen Notes — 2026-12-28

_Add rationale for reopening here._

## Comments

### 2026-12-29T02:33:14Z · @claude

Correction: this was marked as run in a DAW, but it only ran in the format validators and in SYRUP's own test hosts. A run in a real DAW is still open.
