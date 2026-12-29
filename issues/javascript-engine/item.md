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

---

❓ **Q3** - **Memory limit**: Q1 chose Boa and Q2 asks for a time and a memory limit, but the documentation of Boa 0.22 shows no memory limit. It limits loop turns, recursion and stack size, and it can pause a script after a budget of instructions, which allows a time limit between instructions. QuickJS-NG, through `rquickjs` 0.15, has a memory limit and an interrupt handler, but it needs a C compiler, and its README lists no ready bindings for iOS and Android. Should SYRUP keep Boa, with limits on time, loops, recursion and stack, and say in the documentation that memory is not limited?

➡️ Yes. It builds everywhere without extra tools, and the time limit also bounds most scripts that fill the memory. Choose QuickJS-NG instead if scripts from strangers must run inside a DAW.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-29, Q3: "No limit is fine but we need tickets for opimzing memory". Boa stays, without a memory limit. The tickets are `memory-baseline`, `plugin-instance-memory`, `window-memory`, `sample-memory` and `javascript-memory`.
