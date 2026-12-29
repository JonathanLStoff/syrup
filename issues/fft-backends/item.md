---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-process-context']
closed: 2026-12-28
---

# Add the FFT with swappable backends

**TLDR:** Frequency analysis, with optional faster libraries.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [x] Real and complex transforms with no allocation after setup
- [x] Opt-in `fft-fftw-shared`, `fft-fftw-static` and `fft-intel-mkl`

## Facts

- FFTW is GPL unless a commercial license is bought.

## Design questions

❓ **Q1** - **Default FFT**: Should the default backend be `rustfft` with `realfft`, instead of an in-tree FFT?

➡️ Yes. Both are pure Rust, permissively licensed and already SIMD-optimized.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T07:18:18Z · @claude

RealFft and ComplexFft work over realfft and rustfft. The optional FFTW and MKL backends are missing.

## Resolution

### 2026-12-28T19:04:10Z · @issuectl

rustfft by default; fft-fftw-shared, fft-fftw-static and fft-intel-mkl as options. Checked on Windows (FFTW DLL, MKL) and Linux (FFTW static and shared): errors below 4e-7, no memory use after setup. rustfft was as fast or faster at 512 samples and up.
