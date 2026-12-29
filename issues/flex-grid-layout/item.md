---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@component-tree-input']
closed: 2026-12-28
---

# Add FlexBox and Grid layout

**TLDR:** Flexible row, column and grid layouts.

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] Layout managers with gap, padding and margins, using `f32` bounds

## Design questions

❓ **Q1** - **Layout crate**: Should layout use the `taffy` crate behind SYRUP's API?

➡️ Yes. It implements both CSS models in pure Rust.

---

❓ **Q2** - **Container**: Should one `Panel` component place its children as a row, a column or a grid?

➡️ Yes. Panels inside panels are solved together, so one change of size settles in one pass.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T21:56:52Z · @issuectl

Panel with rows, columns and grids on taffy. Checked with nested panels at two window sizes, hidden and removed children.
