---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@native-child-windows']
---

# Add explicit OpenGL and OpenGL ES contexts

**TLDR:** Lets interfaces draw with OpenGL.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [ ] Contexts in SYRUP windows and DAW child views
- [ ] Automatic OpenGL ES on embedded Linux, iOS and Android

## Facts

- macOS has deprecated OpenGL and stops at version 4.1.

## Design questions

❓ **Q1** - **OpenGL version**: Should the desktop minimum be OpenGL 3.2 core and the mobile minimum OpenGL ES 3.0?

➡️ Yes. Every Tier 1 platform supports those.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
