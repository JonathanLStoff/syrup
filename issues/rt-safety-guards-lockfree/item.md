---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: core-events-data
labels: [rt-safety, core]
---

# Strict lock-free RT-safety guards, audio-thread allocation/syscall asserts, and lock-free queues

## Goal

Make real-time safety enforceable by construction and verified automatically at runtime: **zero blocking locks on audio threads**, built-in **audio-thread allocation & syscall assertions**, and batteries-included **lock-free data structures & RT allocators**.

## Scope

- **Zero Blocking Locks in SYRUP Audio Paths**:
  - Guarantee lock-free audio callbacks across `AudioProcessorPlayer`, `AudioProcessorGraph` (no reallocations on variable block sizes), parameter attachments, and message-thread checks (`is_message_thread()` without mutexes).
- **Built-In RT-Safety Verification Guards**:
  - Opt-in debug/test `assert_no_rt_allocs` and syscall/lock detector wrapping `process_block` (panicking or logging immediately if any heap allocation, mutex lock, or blocking syscall occurs on the audio thread).
  - Support for Clang RealtimeSanitizer (RTSan) where available on C/C++ FFI bridges.
- **High-Level Lock-Free Primitives (`syrup-core`)**:
  - Ergonomic SPSC, MPSC, and MPMC bounded lock-free queues, variable-size audio-to-UI telemetry ring buffers, wait-free triple-buffers (`TripleBuffer<T>`), `FixedSizeFunction` (stack-allocated closures), and pre-allocated RT-safe arena/slab pool allocators.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `rt-lockfree-primitives`: Add lock-free queues, triple buffers and RT pools
- `rt-alloc-guard`: Detect allocations, locks and syscalls on the audio thread
- `rt-path-audit`: Prove SYRUP's own audio paths are lock-free
