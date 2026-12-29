---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@image-codecs']
---

# Add the headless SVG parser and renderer

**TLDR:** Reads and draws SVG images.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [x] Render to pixels without GUI crates
- [x] Convert to `Drawable` paths for the renderers

## Design questions

❓ **Q1** - **SVG crate**: Should this use `usvg` and `resvg`, without support for scripts and external links?

➡️ Yes. They are pure Rust, and leaving those out keeps untrusted files safe.

---

❓ **Q2** - **Effects without shapes**: Should filters, masks, patterns and pictures inside of an SVG file become pixels at the scale of the screen, while everything else stays shapes?

➡️ Yes. Both renderers then show the whole file, and the pixels are made again only when the size changes.

---

❓ **Q3** - **Fonts in SVG text**: Should text use only the fonts that the app gives and Inter, and not the fonts of the computer?

➡️ Yes. An image then looks the same on every computer.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2 and Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T19:30:56Z · @claude

Svg (syrup feature svg) reads, draws and renders SVG images with resvg 0.50. Fourteen kinds of content were compared with resvg's own picture at two scales, on the processor and on the graphics card of this Mac: the average difference is at most 1.13 of 255, at smooth edges. Links to files open nothing, although usvg opens them by default. 120,000 damaged files in one minute without a crash. Compiles for iOS, Android and Windows but was not run there. shape-rendering=crispEdges is drawn with smooth edges.
