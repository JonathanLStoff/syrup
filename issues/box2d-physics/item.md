---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: low
epic: video-and-physics
labels: [gui]
blocked_by: ['@component-tree-input']
---

# Add the 2D physics crate

**TLDR:** 2D physics for interfaces and games.

## Scope

Part of `video-and-physics`, which holds the full goal and references.

- [x] World, fixtures, joints, collision callbacks and debug drawing

## Design questions

❓ **Q1** - **Box2D backend implementation**: Should `syrup-box2d` wrap pure-Rust `rapier2d` with a Box2D-compatible facade API (avoiding C++ build requirements on all 5 platforms) or bind upstream C/C++ Box2D v3?

➡️ Wrap Box2D v3 (C99) behind an optional C-FFI backend or pure-Rust `rapier2d` facade — recommend pure-Rust `rapier2d` default with an optional `box2d-c` feature if exact C Box2D determinism is required.

---

❓ **Q2** - **Contacts**: Should a world list its contacts after each step (`World::events`), instead of calling a function of yours during the step?

➡️ Yes. The code may then change the world at once. Box2D 3 works the same way. Only `set_filter`, which decides what may touch, is a function that runs during the step.

---

❓ **Q3** - **Joints left out**: Should gears, pulleys and the `box2d-c` feature wait until someone needs them?

➡️ Yes. Rapier has no gears and pulleys, and Box2D 3 dropped them as well. The first answer asks for `box2d-c` only if results must be the same as in Box2D.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2: yes, chosen by the agent.
- 2026-12-29, Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T21:15:06Z · @claude

Built as crates/syrup-box2d (features box2d and box2d-draw) on rapier2d 0.36. Tests compare it with the formulas for free fall, sliding, bounces, pendulums and springs, and check every joint, filters, sensors, queries, wrong numbers and that the same input gives the same result.
