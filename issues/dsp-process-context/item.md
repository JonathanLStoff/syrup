---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: dsp-engine-convolution
labels: [dsp, rt-safety]
blocked_by: ['@audio-buffers-channels']
closed: 2026-12-28
---

# Build the syrup-dsp processing architecture

**TLDR:** How audio blocks connect into a chain.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] `ProcessSpec`, replacing and non-replacing contexts, `AudioBlock`, `ProcessorChain`
- [x] `snapToZero` on by default with a Cargo feature to disable it
- [x] Fast math approximations and lookup tables

## Design questions

❓ **Q1** - **Variable block sizes**: Should every DSP block accept any block size up to the prepared maximum, including zero samples?

➡️ Yes. Hosts send such blocks, and assuming a fixed size is a common crash cause.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped ProcessSpec, ProcessContext, Processor chains, snap-to-zero feature, fast tanh and LookupTable.
