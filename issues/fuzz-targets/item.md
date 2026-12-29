---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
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

- [ ] `cargo-fuzz` targets for each untrusted parser

## Facts

- `cargo-fuzz` needs a nightly compiler, while SYRUP itself targets stable.

## Design questions

❓ **Q1** - **Fuzzing schedule**: Should fuzzing run weekly on Linux CI with a time limit, outside pull requests?

➡️ Yes. Fuzzing needs long runs, and nightly stays out of normal builds.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
