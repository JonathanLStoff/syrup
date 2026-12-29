---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [dsp, infra]
parent: wasm-audioworklet-target
blocked_by: ['@dsp-process-context', '@audio-processor-trait', '@ci-platform-matrix']
---

# Keep the headless crates building for wasm32

**TLDR:** Checks that the core still builds for the web.

## Scope

Part of `wasm-audioworklet-target`, which holds the full goal and references.

- [ ] Check `syrup-core`, `syrup-audio-basics`, `syrup-dsp` and `syrup-audio-processors-headless` against `wasm32-unknown-unknown`

## Facts

- The `wasm32-unknown-unknown` target is not installed on the owner's PC.

## Design questions

❓ **Q1** - **WASM target tier**: Should `wasm32-unknown-unknown` be verified in CI on every PR for all headless core/DSP crates (`syrup-core`, `syrup-audio-basics`, `syrup-dsp`, `syrup-audio-processors-headless`) while desktop/mobile remain the primary native plugin targets?

➡️ Yes — keep headless core + DSP crates `wasm32`-clean in CI from early milestones so browser/AudioWorklet export never rots.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T02:13:07Z · @claude

syrup-core, syrup-audio-basics, syrup-dsp and syrup-audio-processors-headless now compile for wasm32-unknown-unknown, because website/sound needs them. The CI check itself is still to do. The target is now installed on the owner's PC.
