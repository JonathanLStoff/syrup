---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [host, rt-safety]
blocked_by: ['@audio-processor-trait', '@rt-lockfree-primitives']
closed: 2026-12-28
---

# Build the lock-free AudioProcessorGraph

**TLDR:** Connects processors into a graph that can change while playing.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [x] Audio and MIDI routing, cycle detection, latency compensation
- [x] Swap graphs while audio runs, including with changing block sizes

## Design questions

❓ **Q1** - **Parallel processing**: Should the first version run the graph on one audio thread, with multi-core processing as a later ticket?

➡️ Yes. Correct routing and compensation come first, and the API can stay the same.

---

❓ **Q2** - **Feedback**: Should the graph refuse a connection that feeds sound back into itself?

➡️ Yes. Such a loop has no right order to run in. A plugin that wants feedback can build it with a delay line inside one processor.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:58:22Z · @issuectl

Shipped Graph and GraphProcessor. Paths line up to the sample, and 16,707 changes while another thread processed audio caused no error and no allocation. Runs on one thread, as decided.
