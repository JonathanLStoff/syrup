---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [dsp, rt-safety]
parent: sample-accurate-automation-polymod
blocked_by: ['@parameters-state']
closed: 2026-12-28
---

# Apply automation at exact sample positions

**TLDR:** Applies host automation at the exact sample.

## Scope

Part of `sample-accurate-automation-polymod`, which holds the full goal and references.

- [x] Ramp and step events inside a block, with switches never ramped
- [x] Block splitter and per-sample iterators
- [x] Same output at 64 and 1024 samples per block

## Design questions

❓ **Q1** - **Sub-block granularity default**: Should SYRUP's automatic block-splitting helper default to splitting on every automation breakpoint (exact sample accuracy) with an opt-in fixed control-rate quantum (e.g., 16/32 samples) for heavy filter coefficient recalculation?

➡️ Yes — exact sample-accurate breakpoints by default with an opt-in control-rate quantum for expensive coefficient updates.

---

❓ **Q2** - **Lines between points**: Should lines between VST3 automation points be straight in normalized units?

➡️ Yes. VST3 defines them so.

---

❓ **Q3** - **Limit for the split**: Should the plugin choose how often a block is split while a value moves, with no split by default?

➡️ Yes. Processors that read each frame then pay nothing.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:05:31Z · @issuectl

Ramps and steps with per-frame values. Output is the same at host blocks of 1 to 1024 frames.
