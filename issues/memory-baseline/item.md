---
created: 2026-12-29
updated: 2026-12-29
type: task
status: open
priority: normal
epic: core-events-data
labels: [rt-safety]
---

# Measure how much memory plugins use

**TLDR:** Shows how much memory each plugin and window takes, so that savings can be proven.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [ ] A command that loads 1, 10 and 50 instances of an example plugin and reports the memory for each one
- [ ] The same with the window open and closed again
- [ ] A stored result that shows when a change needs more memory

## Facts

- Nothing measures this today. The memory check in debug builds only finds allocations on the audio thread.
- `bench-measure-baseline` compares sound quality, not memory.

## Design questions

❓ **Q1** - **What fails the check**: Should a rise of more than 10 percent over the stored result fail the check?

➡️ Yes. Smaller changes come from the system and would raise false alarms.

---

❓ **Q2** - **Which plugins**: Should it measure the Compressor, the Poly Synth and the Vocoder in release builds?

➡️ Yes. They cover a small effect, an instrument and a large effect.
