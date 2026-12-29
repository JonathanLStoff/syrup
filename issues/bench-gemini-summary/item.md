---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
labels: [dsp]
parent: dsp-test-bench
blocked_by: ['@bench-measure-baseline']
---

# Explain bench results with Gemini

**TLDR:** Optional AI explanation of a benchmark report.

## Scope

Part of `dsp-test-bench`, which holds the full goal and references.

- [ ] Optional text summary of a finished report
- [ ] Never changes pass or fail

## Design questions

❓ **Q1** - **Opt-in only**: Should this run only with an explicit flag, sending the measurements but no source code or audio?

➡️ Yes. The bench stays usable offline, and nothing leaves the machine by accident.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
