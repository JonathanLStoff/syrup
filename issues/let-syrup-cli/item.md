---
created: 2026-12-28
updated: 2026-12-29
type: improvement
status: testing
priority: low
epic: platforms-cli-ci
---

# Let syrup-cli be published without files outside its folder

**TLDR:** `cargo syrup new` uses two files from `packages/syrup-ui`, which crates.io would leave out.

`crates/syrup-cli/src/new.rs` includes `syrup.ts` and `react.ts` from `packages/syrup-ui/src`. `cargo install --path` and `--git` work. `cargo publish` would fail.

Fix: `@syrup/ui` stays in this repository. `npm run build` copies the two files into `crates/syrup-cli/assets`, which is part of the crate.

## Design questions

None.

## Decided

- 2026-12-29, by the owner: `@syrup/ui` is not published to npm, because nobody uses it without the SYRUP crate.

## Comments

### 2026-12-29T14:32:41Z · @claude

Done as decided. A project made by cargo syrup new is identical to before, and cargo package lists both files. A real cargo publish was not tried, because the other SYRUP crates are not on crates.io.
