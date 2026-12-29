---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [infra, docs]
parent: syrup-mcp-and-llms-txt
blocked_by: ['@cli-bundler-config', '@llms-txt-index']
---

# Ship a read-only SYRUP MCP server

**TLDR:** Lets AI tools look up SYRUP's API.

## Scope

Part of `syrup-mcp-and-llms-txt`, which holds the full goal and references.

- [ ] Tools to search module APIs, query DSP blocks, inspect `@syrup/ui` props and events, look up platform/format matrices and Linux dependencies
- [ ] Validate `[package.metadata.syrup]` manifests

## Design questions

❓ **Q1** - **Distribution of `syrup-mcp`**: Should `syrup-mcp` ship as a subcommand of `syrup-cli` (`cargo syrup mcp`) so developers get it automatically with zero separate install?

➡️ Yes — expose it directly as `cargo syrup mcp` (stdio MCP transport) bundled inside `syrup-cli`.

---

❓ **Q2** - **Offline index**: Should the server answer from an index embedded in the binary at build time, with no network access?

➡️ Yes. Answers then match the installed version and work offline.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
