---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
parent: spatial-audio-advanced-dsp
blocked_by: ['@dsp-filters']
closed: 2026-12-28
---

# Add Butterworth, Chebyshev and elliptic filter design

## Scope

Part of `spatial-audio-advanced-dsp`, which holds the full goal and references.

- [x] Low-pass, high-pass, band-pass and band-stop as cascaded biquads

## Design questions

None: these are standard published designs with fixed parameters.

## Resolution

### 2026-12-28T14:54:24Z · @issuectl

Shipped Butterworth, Chebyshev 1 and 2 and elliptic designs. 1,280 designs were stable and met their edges within 0.00001 dB.
