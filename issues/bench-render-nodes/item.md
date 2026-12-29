---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
labels: [dsp]
parent: dsp-test-bench
blocked_by: ['@dsp-process-context', '@wav-aiff-formats']
---

# Render test signals through any DSP node

**TLDR:** Renders test sounds through any audio block.

## Scope

Part of `dsp-test-bench`, which holds the full goal and references.

- [ ] One command that writes impulse and sine-sweep WAVs for a chosen node
- [ ] Common sample rates (44.1 to 192 kHz) and block sizes (1 to 2048)
- [ ] Identical output on every run

## Design questions

❓ **Q1** - **Render format**: Should renders be 32-bit float WAV, so distortion below the 24-bit floor stays measurable?

➡️ Yes. Integer output would add its own error to the measurement.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
