---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: core-events-data
labels: [core, infra]
parent: security-hardening-sbom-pluginval
blocked_by: ['@parser-hardening', '@archive-hardening', '@preset-manager-core']
---

# Fuzz the file, network and preset parsers

**TLDR:** Feeds random data to the file readers to find crashes.

## Scope

Part of `security-hardening-sbom-pluginval`, which holds the full goal and references.

- [x] `cargo-fuzz` targets for each untrusted parser

## Facts

- `cargo-fuzz` needs a nightly compiler, while SYRUP itself targets stable.

## Design questions

❓ **Q1** - **Fuzzing schedule**: Should fuzzing run weekly on Linux CI with a time limit, outside pull requests?

➡️ Yes. Fuzzing needs long runs, and nightly stays out of normal builds.

❓ **Q2** - **Example files**: Should a small program write the example files that fuzzing starts from, instead of keeping them in the repository?

➡️ Yes. `fuzz/src/seeds.rs` makes them with SYRUP's own writers, so they follow every change of a format.

❓ **Q3** - **Audio decoders**: Should panics inside the audio decoders be ignored while fuzzing?

➡️ Yes. `guarded` in `crates/syrup-audio-formats/src/read.rs` turns them into errors. Panics that get out still count, and so do memory errors, endless loops and large memory use.

❓ **Q4** - **Time**: Should the weekly run give each target 15 minutes?

➡️ Yes. The 11 targets run next to each other, and what they learn is kept for the next week.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2 to Q4: yes, chosen by the agent.
- 2026-12-29: the owner allowed nightly Rust on this Mac.

## Comments

### 2026-12-29T17:48:14Z · @claude

11 targets in fuzz/, make fuzz, and a weekly run in .github/workflows/fuzz.yml. First runs on this Mac, one to two minutes for each target, found one bug: long numbers changed when JSON was read and saved, also in presets. Fixed with serde_json's float_roundtrip in Cargo.toml. No crash is open. Not checked: the workflow on GitHub, and the Linux build.
