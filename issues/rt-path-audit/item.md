---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [rt-safety]
parent: rt-safety-guards-lockfree
blocked_by: ['@rt-alloc-guard', '@processor-graph', '@transport-playback', '@parameters-state']
closed: 2026-12-28
---

# Prove SYRUP's own audio paths are lock-free

## Scope

Part of `rt-safety-guards-lockfree`, which holds the full goal and references.

- [x] `AudioProcessorPlayer`, `AudioProcessorGraph` with changing block sizes, parameter attachments
- [x] Fix every violation the guard reports

## Design questions

None: the rule is already fixed by ADR-0003 (strictly lock-free and allocation-free callbacks).

## Resolution

### 2026-12-28T18:57:45Z · @issuectl

DSP processors, convolution while impulses load, synth, graph while nodes are added and removed, processor player, sound mixer, transport and the device bridge ran with changing block sizes on Windows and Linux: 0 heap operations, 0 sanitizer reports. Nothing had to be fixed.
