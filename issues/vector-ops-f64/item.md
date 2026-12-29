---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
parent: spatial-audio-advanced-dsp
blocked_by: ['@simd-register']
---

# Complete the SIMD vector operations for f32 and f64

## Scope

Part of `spatial-audio-advanced-dsp`, which holds the full goal and references.

- [ ] Divide, horizontal sum, min/max and dot product
- [ ] AVX2/SSE and NEON for both types

## Design questions

None: the operations and instruction sets are listed, and results must match the scalar version.
