---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@graphics-context-wgpu']
---

# Add text shaping and variable fonts

**TLDR:** Draws text correctly in every script.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [x] Unicode shaping with fallback fonts
- [x] Weight, width, slant and custom axes

## Facts

- Bidirectional text, OpenType toggles and the glyph cache are in `bidi-glyph-cache`.

## Design questions

❓ **Q1** - **Default font**: Should SYRUP embed one open-licensed font as its default, with system fonts used only for missing scripts?

➡️ Yes. UIs then look the same on all five platforms.

---

❓ **Q2** - **The default font**: Should the built-in font be Inter?

➡️ Yes. It is made for interfaces, has all weights in one variable file (877 KB) and its Open Font License allows shipping it inside plugins. The licence text is next to it.

---

❓ **Q3** - **The text engine**: Should `parley` do shaping, line breaks and fallback fonts?

➡️ Yes. It comes from the same project as the renderer and covers Arabic, Indic, Thai, Chinese, Japanese, Korean and emoji. It raises the oldest Rust for `graphics` to 1.96.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T21:04:42Z · @claude

Checked on Windows: 9 scripts, emoji, 5 weights, imitated italic, both renderers within 4 of 255 levels. Fonts of macOS, iOS and Android are not checked. The width axis is written but Inter has none, so it has not been seen.
