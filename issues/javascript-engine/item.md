---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@core-foundation']
---

# Add the embedded JavaScript engine

**TLDR:** Runs small JavaScript scripts inside an app or plugin.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [ ] `JavascriptEngine` for scripts, preset automation and expressions
- [ ] Native functions and objects

## Design questions

❓ **Q1** - **Embedded JavaScript engine crate**: Should `syrup-javascript` use pure-Rust `boa_engine` (zero C compiler needed across all 5 platforms, `#![forbid(unsafe_code)]`-friendly) or QuickJS-NG via C FFI?

➡️ Use pure-Rust `boa_engine` by default behind `JavascriptEngine` (zero C toolchain across iOS/Android/Windows/macOS/Linux), with engine internals encapsulated so an alternative backend could be swapped later.

---

❓ **Q2** - **Runaway scripts**: Should every script run with a time and memory limit by default?

➡️ Yes. A user script must not freeze the DAW.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
