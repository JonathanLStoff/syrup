---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: dsp-engine-convolution
labels: [dsp]
blocked_by: ['@dsp-process-context']
---

# Add the SIMDRegister abstraction

**TLDR:** Processes several samples at once on each processor type.

## Scope

Part of `dsp-engine-convolution`, which holds the full goal and references.

- [ ] `f32` and `f64` registers for SSE/AVX and NEON with a scalar fallback
- [ ] `unsafe` isolated in its own crate

## Design questions

❓ **Q1** - **SIMD implementation on Rust 2024 stable**: Should `SIMDRegister` use stable `wide` / target-arch intrinsics (`std::arch` isolated in `syrup-dsp-simd`) rather than nightly `std::simd`, so SYRUP builds cleanly on stable Rust 1.85+?

➡️ Yes — use stable `std::arch` intrinsics (isolated with `// SAFETY:` proofs) so SYRUP never requires a nightly compiler.

---

❓ **Q2** - **CPU detection**: Should x86 builds pick AVX2 at runtime, with SSE2 as the baseline?

➡️ Yes. One binary then runs on old and new CPUs.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
