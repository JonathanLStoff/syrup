---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: graphics-text-opengl
labels: [gui]
parent: gpu-shaders-blurs-dithering
blocked_by: ['@graphics-context-wgpu']
---

# Expose a public WGSL shader and compute API

**TLDR:** Lets developers write their own graphics shaders.

## Scope

Part of `gpu-shaders-blurs-dithering`, which holds the full goal and references.

- [x] Custom render and compute passes inside a component
- [ ] Metal, Vulkan and Direct3D 12 (WebGPU is in `webgpu-canvas`)

## Design questions

❓ **Q1** - **Shader authoring language**: Should SYRUP standardize on **WGSL** (native to `wgpu` and WebGPU, zero external shader-compiler binary required) with optional build-time GLSL/Slang translation via `naga`?

➡️ Yes — WGSL as the primary first-class shader language, with optional `naga`-backed GLSL front-end support for porting existing shaders.

---

❓ **Q2** - **Without a GPU**: When only the software renderer is available, should a shader component call a plugin-supplied fallback paint function?

➡️ Yes. The plugin still opens, and the author decides what appears.

---

❓ **Q3** - **Access to the graphics card**: Should components get the `wgpu` device itself for passes of their own, next to the simple `Shader` type?

➡️ Yes. Every kind of pass is possible, and `Shader` covers the usual case in a few lines. A new major version of `wgpu` then also needs a new version of SYRUP.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T22:19:53Z · @claude

Checked on Direct3D 12 with WGSL, GLSL, a compute pass, a broken shader and the processor fallback. Not run on Metal, or on Vulkan with a real card.
