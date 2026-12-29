---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
labels: [dsp, infra]
parent: dsp-test-bench
blocked_by: ['@bench-render-nodes']
---

# Measure renders and compare them with a baseline

**TLDR:** Measures audio quality and warns when it gets worse.

## Scope

Part of `dsp-test-bench`, which holds the full goal and references.

- [ ] Python script reporting THD, aliasing level and latency in samples
- [ ] Stored baseline with a tolerance per metric; exit code fails on a regression

## Facts

- Python 3.13 is installed on the owner's PC.

## Design questions

❓ **Q1** - **Python packages**: Should the script use `numpy` and `scipy`, listed in a requirements file beside it?

➡️ Yes. Hand-written FFT and peak code in plain Python would be slow and less trustworthy.

---

❓ **Q2** - **Updating a baseline**: Should a baseline change only through an explicit `--update-baseline` flag, reviewed in the commit?

➡️ Yes. A regression should never become the new normal silently.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
