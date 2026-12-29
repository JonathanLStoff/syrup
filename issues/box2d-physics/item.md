---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: video-and-physics
labels: [gui]
blocked_by: ['@component-tree-input']
---

# Add the 2D physics crate

**TLDR:** 2D physics for interfaces and games.

## Scope

Part of `video-and-physics`, which holds the full goal and references.

- [ ] World, fixtures, joints, collision callbacks and debug drawing

## Design questions

❓ **Q1** - **Box2D backend implementation**: Should `syrup-box2d` wrap pure-Rust `rapier2d` with a Box2D-compatible facade API (avoiding C++ build requirements on all 5 platforms) or bind upstream C/C++ Box2D v3?

➡️ Wrap Box2D v3 (C99) behind an optional C-FFI backend or pure-Rust `rapier2d` facade — recommend pure-Rust `rapier2d` default with an optional `box2d-c` feature if exact C Box2D determinism is required.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
