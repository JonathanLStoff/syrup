---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: gui-widgets-animation
labels: [gui]
parent: declarative-ui-inspector-profiler
blocked_by: ['@flex-grid-layout', '@look-and-feel', '@animation-crate']
---

# Add declarative layouts, stylesheets and hot reload

**TLDR:** Describes native interfaces with stylesheets and reloads them live.

## Scope

Part of `declarative-ui-inspector-profiler`, which holds the full goal and references.

- [ ] Component tree builder and CSS-like stylesheet with hover, focus and active states
- [ ] Style and layout reload without rebuilding
- [ ] Thread-safe `repaint()` merged onto the display refresh

## Design questions

❓ **Q1** - **CSS subset**: Should stylesheets support a documented CSS subset (classes, states, variables, flex and grid) and report unknown properties as errors?

➡️ Yes. Full CSS is a browser's job, and silent failures are hard to debug.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
