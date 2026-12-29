---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@image-codecs']
---

# Add the headless SVG parser and renderer

**TLDR:** Reads and draws SVG images.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [ ] Render to pixels without GUI crates
- [ ] Convert to `Drawable` paths for the renderers

## Design questions

❓ **Q1** - **SVG crate**: Should this use `usvg` and `resvg`, without support for scripts and external links?

➡️ Yes. They are pure Rust, and leaving those out keeps untrusted files safe.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
