---
created: 2026-12-28
updated: 2026-12-28
type: story
status: open
priority: normal
related: ['@dsp-engine-convolution']
---

# DSP test bench for THD, aliasing and latency

## Description

Render impulse and sine-sweep WAVs through each DSP node, measure them with Python, and catch regressions before loading a plugin in Pro Tools. The measurements decide pass or fail; Gemini only explains the results.

## Acceptance Criteria

- [ ] One command renders impulse and sine-sweep WAVs for a chosen node
- [ ] Reports THD, aliasing level and latency in samples
- [ ] Compares against a stored baseline with a tolerance per metric
- [ ] Covers common sample rates and block sizes
- [ ] Output is repeatable from run to run

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `bench-render-nodes`: Render test signals through any DSP node
- `bench-measure-baseline`: Measure renders and compare them with a baseline
- `bench-gemini-summary`: Explain bench results with Gemini
