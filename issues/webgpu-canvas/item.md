---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: gui-widgets-animation
blocked_by: ['@wasm-ci-check']
---

# Draw native components in a browser through WebGPU

**TLDR:** Show native components on a web page.

## Scope

- [ ] Open the graphics card without blocking, because a browser cannot wait (`crates/syrup-graphics/src/gpu.rs` uses `pollster::block_on`)
- [ ] A renderer for an HTML canvas, with input from the page
- [ ] `ShaderView` and the other components run on it

## Facts

- Shaders are WGSL already, and `vello_gpu` draws on WebGPU.
- Plugins in a browser can use the React controls today.

## Design questions

❓ **Q1** - **Without WebGPU**: Should the canvas use the processor renderer in browsers without WebGPU?

➡️ Yes. The renderer exists already and the picture stays the same.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
