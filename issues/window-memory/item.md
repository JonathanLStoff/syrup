---
created: 2026-12-29
updated: 2026-12-29
type: improvement
status: open
priority: normal
epic: graphics-text-opengl
labels: [gui]
blocked_by: ['@memory-baseline']
---

# Use less memory for open and closed windows

**TLDR:** Windows should share fonts and pictures, and give memory back when they close.

## Scope

Part of `graphics-text-opengl`, which holds the full goal and references.

- [ ] Share the font collection between native windows
- [ ] Give back pictures, SVG pixels and graphics memory when a window closes
- [ ] Measure WebView windows, whose memory sits in processes of the system
- [ ] Compare with the result of `memory-baseline`

## Facts

- `crates/syrup-gui-basics/src/tree.rs` makes a new `Fonts` for each window.
- An `Svg` keeps the pixels of filters, masks, patterns and pictures while it exists. One part can have up to 4096 x 4096 pixels, which is 64 MB.
- All windows of a plugin already share one graphics card connection.

## Design questions

❓ **Q1** - **Closed windows**: Should a closed native window free everything, even if it then opens a little slower?

➡️ Yes. Most windows in a large project are closed.
