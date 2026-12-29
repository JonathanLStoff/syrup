---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@workspace-crate-layout']
---

# Build the GraphicsContext and wgpu renderer

**TLDR:** Draws native interfaces on the graphics card.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [x] Paths, strokes, fills, gradients, clipping, transforms and images behind one trait
- [x] Metal, Vulkan and DX12, and GLES on Android

## Facts

- `vtome` 0.3.15 uses `wgpu` 30. The vector engine must accept the same version, or apps with video build two copies. Not checked yet for `vello`.

## Design questions

❓ **Q1** - **`wgpu` 2D vector engine choice**: Should `syrup-graphics`'s primary `wgpu` vector backend wrap `vello` (GPU compute-shader vector rendering with `tiny-skia` CPU fallback), or build a custom tessellating `wgpu` renderer (`lyon`)?

➡️ Use `vello` on `wgpu` with `tiny-skia` / SIMD software fallback behind `syrup-graphics`'s `GraphicsContext` trait so the backend stays swappable.

---

❓ **Q2** - **Shared GPU device**: Should all editor windows of one plugin binary in a process share one GPU device?

➡️ Yes. A device per instance wastes memory and slows opening in large sessions.

---

❓ **Q3** - **Which part of vello**: Should SYRUP use `vello_gpu`, the newer renderer of the vello project, instead of the compute-shader one?

➡️ Yes. It works without compute shaders, so older cards and GLES can draw too. It uses `wgpu` 30, the same as `vtome`.

---

❓ **Q4** - **Cards that draw wrongly**: Should SYRUP draw a small test picture when it opens a graphics card, and use the processor if the picture is wrong?

➡️ Yes. The driver of Linux inside Windows drew white boxes without reporting an error. The test takes 5 to 20 ms, once.

---

❓ **Q5** - **Card interfaces**: Should Windows use only DX12, and OpenGL ES only be tried on Android?

➡️ Yes. On the test computer Vulkan without vertical sync and OpenGL showed nothing inside a parent window, and the OpenGL driver crashed on Linux under WSL. The processor draws where these are missing.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q5: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T20:57:53Z · @claude

Drawn and checked on Windows with Vulkan, DX12 and GLES into pictures, and with DX12 in windows. Metal compiles but has not run. Losing the card while a window is open is written but was not forced.

### 2026-12-28T21:45:34Z · @claude

Losing the card while a window is open was forced on Windows and recovers. Drivers stay loaded on Linux until the process ends, because a rejected driver crashed the process when its thread ended.
