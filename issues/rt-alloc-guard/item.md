---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: core-events-data
labels: [rt-safety, core]
parent: rt-safety-guards-lockfree
blocked_by: ['@rt-lockfree-primitives']
closed: 2026-12-28
---

# Detect allocations, locks and syscalls on the audio thread

**TLDR:** Catches code that is unsafe on the audio thread.

## Scope

Part of `rt-safety-guards-lockfree`, which holds the full goal and references.

- [x] `assert_no_rt_allocs` around `process_block`
- [x] Lock and blocking-syscall detection
- [x] Clang RealtimeSanitizer support for C/C++ bridges

## Design questions

❓ **Q1** - **Default behavior of `assert_no_rt_allocs` in debug builds**: Should `syrup-audio-plugin-client` enable audio-thread allocation checking automatically in `debug_assertions` builds (with an opt-out feature for profiling)?

➡️ Yes — enable `assert_no_rt_allocs` by default in debug/test builds so RT bugs are caught immediately during local development.

---

❓ **Q2** - **Violation response**: Should a violation panic in tests, and log once per call site when running inside a DAW?

➡️ Yes. Tests must fail, but a debug plugin should not crash the owner's DAW session.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Resolution

### 2026-12-28T18:57:45Z · @issuectl

Memory check in debug builds, plus the sanitizer feature (RealtimeSanitizer) for locks and system calls on Linux, macOS and iOS. Checked on Linux: a contended lock, printing and an allocation are all reported. Not run on macOS or iOS. Windows has no RealtimeSanitizer.
