---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: graphics-text-opengl
labels: [gui]
parent: gpu-shaders-blurs-dithering
blocked_by: ['@text-shaping-fonts', '@software-renderer']
---

# Add bidirectional text, OpenType features and a glyph cache

**TLDR:** Right-to-left text, font features and faster text drawing.

## Scope

Part of `gpu-shaders-blurs-dithering`, which holds the full goal and references.

- [x] Full Unicode BiDi
- [x] Tabular numerals and ligature toggles
- [x] Glyph cache shared by GPU and CPU

## Design questions

❓ **Q1** - **Tabular numerals**: Should numeric readouts use tabular numerals by default?

➡️ Yes. Meter and knob values stop jumping sideways as they change.

---

❓ **Q2** - **Glyph cache**: Should SYRUP use the glyph outline cache of the renderer, and leave its experimental glyph atlas off?

➡️ Yes. Its authors do not recommend the atlas yet. A full page of text takes about 3 ms on the processor without it.

---

❓ **Q3** - **Caret in mixed text**: Should a caret be a type of its own instead of a number?

➡️ Yes. Where the reading direction changes, one position in the string has two places on screen.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T21:04:42Z · @claude

Bidirectional text, carets, selections and features work. Closing waits for the value readouts in basic-widgets, which have to use even digits by default.
