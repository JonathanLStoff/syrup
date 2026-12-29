---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@graphics-context-wgpu']
closed: 2026-12-28
---

# Add the CPU software renderer

**TLDR:** Draws without a graphics card.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [x] `PixelARGB` layout suited to auto-vectorization
- [x] Automatic fallback when no GPU device can be created
- [x] Dirty-region repaint

## Design questions

❓ **Q1** - **Matching output**: Should CPU and GPU output be allowed to differ slightly at antialiased edges, checked with an image tolerance?

➡️ Yes. Exact pixel equality between two rasterizers is not realistic.

---

❓ **Q2** - **The processor renderer**: Should `vello_cpu` replace `tiny-skia`?

➡️ Yes. It is the same engine as the graphics card path, so both draw text, gradients and shadows alike. It uses SIMD on x86 and ARM.

---

❓ **Q3** - **An imitated graphics card**: Should SYRUP draw with the processor when the system only imitates a graphics card?

➡️ Yes. Drawing directly is faster than an imitated card.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T20:57:53Z · @issuectl

SoftwareRenderer with SIMD (vello_cpu), partial repaint (0.4 to 0.6 ms for one knob at 1200x800) and automatic fallback, seen working on Linux without a usable card. Within 2 of 255 levels of the graphics card on Windows.
