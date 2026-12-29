---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [dsp, rt-safety]
---

# Real-Time DSP Engine, SIMD, FFT & Partitioned Convolution

## Goal

Build `syrup-dsp`, a sample-rate- and channel-agnostic, allocation-free real-time DSP framework with SIMD acceleration, pluggable FFT backends, wait-free partitioned convolution, core building blocks, and integration with `atome`'s 17 built-in effects.

## Scope

- **Processing Architecture**: `ProcessSpec`, `ProcessContextReplacing` / `ProcessContextNonReplacing`, `ProcessorChain`, `AudioBlock`, `ScopedNoDenormals`, and `snapToZero` (enabled by default, configurable via Cargo feature).
- **SIMD & Math**: Portable `SIMDRegister` abstraction (opt-in `simd` feature, isolated `unsafe` backend), fast math approximations, lookup tables.
- **FFT Backends**: Built-in pure-Rust fallback FFT (`rustfft`/in-tree), plus opt-in `fft-fftw-shared`, `fft-fftw-static` (subject to FFTW licensing), and `fft-intel-mkl` backends.
- **Wait-Free Partitioned Convolution**: Fixed-latency and non-uniform partitioned frequency-domain `Convolution` engine with wait-free `loadImpulseResponse()` from file, memory stream, or `AudioBuffer` (mono/stereo, trimming, normalization).
- **Building Blocks**: Digital filters (IIR, FIR with debug/assertion checks, State-Variable Filter, Ladder), `Oversampling` (polyphase IIR/FIR 2x–16x), `Oscillator` (callback & wavetable), `Phaser` (LFO all-pass modulation), waveshaping, dynamics, delay lines, and unified wrappers for `atome`'s 17 built-in effects.

## Architecture References

- [ADR-0003](../../docs/adr/0003-graphics-webview-dsp-and-tooling.md)
- [docs/modules.md](../../docs/modules.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `dsp-process-context`: Build the syrup-dsp processing architecture
- `simd-register`: Add the SIMDRegister abstraction
- `fft-backends`: Add the FFT with swappable backends
- `partitioned-convolution`: Build the wait-free partitioned convolution engine
- `dsp-filters`: Add IIR and FIR filters
- `dsp-oversampling`: Add 2x to 16x oversampling
- `dsp-oscillators-phaser`: Add oscillators, waveshaping and the phaser block
- `dsp-dynamics-delay`: Add dynamics processors and delay lines
- `atome-effect-wrappers`: Wrap atome's built-in effects for syrup-dsp
