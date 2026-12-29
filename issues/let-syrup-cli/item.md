---
created: 2026-12-28
updated: 2026-12-28
type: improvement
status: open
priority: low
epic: platforms-cli-ci
---

# Let syrup-cli be published without files outside its folder

**TLDR:** `cargo syrup new` uses two files from `packages/syrup-ui`, which crates.io would leave out.

`crates/syrup-cli/src/new.rs` includes `syrup.ts` and `react.ts` from `packages/syrup-ui/src`. `cargo install --path` and `--git` work. `cargo publish` would fail.

Proper fix: publish `@syrup/ui` to npm and let the template depend on it.

## Design questions

None: the fix follows from publishing `@syrup/ui`.
