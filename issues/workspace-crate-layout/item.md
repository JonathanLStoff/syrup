---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: platforms-cli-ci
labels: [infra]
closed: 2026-12-28
---

# Create the syrup-* workspace crates and umbrella feature routing

**TLDR:** How the project is split into crates.

## Scope

Part of `platforms-cli-ci`, which holds the full goal and references.

- [x] Create each `syrup-*` crate when its first real code lands, re-exported by the umbrella `syrup` crate behind Cargo features
- [x] Edition 2024, MSRV 1.85+, shared workspace lints, `#![forbid(unsafe_code)]` on the safe crates
- [x] Keep the headless crates free of GUI dependencies

## Facts

- The workspace has one crate, `crates/syrup`, whose `lib.rs` holds a single constant.
- ADR-0001 sets the MSRV policy and `unsafe` isolation. ADR-0002 lists the crate names and the headless boundary.

## Design questions

❓ **Q1** - **Empty crates**: Should a crate be added only when its first working code lands, instead of creating all 24 names up front?

➡️ Yes. Empty crates are placeholders, which `AGENTS.md` forbids.

---

❓ **Q2** - **Default features**: Should the umbrella `syrup` crate default to the headless plugin set (core, events, data structures, audio basics, DSP, processors), with GUI, WebView, video and legacy parts opt-in?

➡️ Yes. Default builds stay small, and a GUI is one feature flag away.

---

❓ **Q3** - **Doc comments**: Should public functions carry short doc comments, although `AGENTS.md` bans explanatory comments?

➡️ Yes. The documentation site and code editors are built from them.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T07:18:18Z · @claude

The workspace builds on Rust 1.85. ringbuf is held at 0.4 because every 0.5 release needs a newer compiler; atome uses 0.5.1, so using atome raises the minimum.

## Resolution

### 2026-12-28T18:05:32Z · @issuectl

Each crate lands with its first code. Rust 1.85 for plugin crates and 1.97 for syrup-audio-formats.
