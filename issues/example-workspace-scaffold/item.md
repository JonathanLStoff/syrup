---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
epic: example-plugins-showcase
labels: [infra, dsp]
blocked_by: ['@export-macro-descriptor']
closed: 2026-12-28
---

# Set up the example plugins workspace

**TLDR:** The folder and build setup for the example plugins.

## Scope

Part of `example-plugins-showcase`, which holds the full goal and references.

- [x] `examples/plugins/` members left out of the default build
- [x] `make examples`
- [x] Shared bundle metadata

## Design questions

❓ **Q1** - **Workspace layout for examples**: Should the 14 example plugins live in `examples/plugins/<name>/` as workspace members excluded from `default-members` (built explicitly via `cargo syrup build` or `--workspace`) so `cargo check` on core crates stays fast?

➡️ Yes — place them under `examples/plugins/<name>/` as workspace members with a dedicated `make examples` target.

---

❓ **Q2** - **Pairing both UI stacks per category**: Each category currently pairs 1 `@syrup/ui` Tauri/`wry` plugin + 1 Native Rust GUI plugin. Do you want that 50/50 split, or should all 14 use `@syrup/ui` Tauri/`wry` by default?

➡️ Keep the 1-WebView + 1-Native split per category so every plugin class validates both UI pipelines (or switch all 14 to `@syrup/ui` if you prefer).

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Resolution

### 2026-12-28T19:27:24Z · @issuectl

Examples are workspace members outside the default build. make examples builds them, and the workspace names one vendor for all.
