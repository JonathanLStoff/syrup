---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: gui-widgets-animation
labels: [gui]
blocked_by: ['@basic-widgets']
closed: 2026-12-28
---

# Add scroll views, lists, tables and trees

## Scope

Part of `gui-widgets-animation`, which holds the full goal and references.

- [x] `ScrollView`, `Viewport`, `ListBox`, `TableListBox`, `TreeView`
- [x] Only visible rows are built

## Design questions

None: behavior follows the platform norm, and row virtualization is already in scope.

## Resolution

### 2026-12-28T22:03:33Z · @issuectl

ScrollView, List, Table and TreeView. Only rows in view are drawn and built. Checked with 100,000 rows, sorting, column widths, tree keys, touch scrolling and pictures.
