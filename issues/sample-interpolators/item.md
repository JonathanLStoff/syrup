---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: audio-devices-midi
labels: [dsp]
blocked_by: ['@audio-buffers-channels']
closed: 2026-12-28
---

# Add the resampling interpolators

## Scope

Part of `audio-devices-midi`, which holds the full goal and references.

- [x] Linear, Lagrange, Catmull-Rom, windowed sinc and zero-order hold
- [x] State carried across blocks

## Design questions

None: the five algorithms are named in the scope and have standard definitions.

## Resolution

### 2026-12-28T07:02:45Z · @issuectl

Shipped Resampler with five interpolation methods and state across blocks.
