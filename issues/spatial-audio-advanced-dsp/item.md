---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: dsp-engine-convolution
labels: [dsp, rt-safety]
---

# Surround, Dolby Atmos (9.1.6), 7th-order Ambisonics, and advanced DSP building blocks

## Goal

Expand `syrup-audio-basics` and `syrup-dsp` with complete **surround / Dolby Atmos / high-order Ambisonics** speaker layouts plus the advanced production DSP building blocks commonly missing from basic audio frameworks.

## Scope

- **Complete Spatial & Surround `AudioChannelSet`**:
  - Mono, Stereo, LCR, LRS, LCRS, Quad, Pentagonal, Hexagonal, Octagonal, 5.0/5.1, 6.0/6.1 (Cine & Music), 7.0/7.1 (DTS & SDDS).
  - Dolby Atmos / ITU height layouts: `5.0.2`, `5.1.2`, `5.0.4`, `5.1.4`, `7.0.2`, `7.1.2`, `7.0.4`, `7.1.4`, `7.0.6`, `7.1.6`, `9.0.4`, `9.1.4`, `9.0.6`, `9.1.6`.
  - Discrete arbitrary channels and **0th–7th order Ambisonics (up to 64 channels, ACN/SN3D)**.
- **Production DSP Library Extensions (`syrup-dsp`)**:
  - Classical & virtual-analog filters: **Butterworth, Chebyshev I/II, Elliptic**, Zero-Delay-Feedback **StateVariableTPTFilter**, **LadderFilter**, `DelayLine`, `BallisticsFilter`, `DryWetMixer`, `ADSR`, `SmoothedValue`.
  - **Real-time polyphonic pitch-shifting & time-stretching** engine (phase-vocoder / Signalsmith-class quality, RT-safe).
  - High-grade **Sample-Rate Conversion (SRC)** (polyphase sinc + variable-ratio resamplers).
  - Complete **`FloatVectorOperations`** (including vectorized divide, horizontal sum, min/max, dot product) and **double-precision (`f64`) SIMD** across x86 AVX2/SSE and **ARM NEON**.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `surround-channel-sets`: Add surround, Atmos and Ambisonics channel layouts
- `classic-filter-design`: Add Butterworth, Chebyshev and elliptic filter design
- `tpt-ladder-utilities`: Add the zero-delay state-variable and ladder filters
- `pitch-time-stretch`: Build real-time pitch shifting and time stretching
- `sample-rate-conversion`: Add high-quality sample-rate conversion
- `vector-ops-f64`: Complete the SIMD vector operations for f32 and f64
