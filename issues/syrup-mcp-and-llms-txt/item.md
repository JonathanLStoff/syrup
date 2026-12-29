---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: normal
epic: platforms-cli-ci
labels: [infra, docs]
---

# Official SYRUP MCP server and auto-generated llms.txt documentation index

## Goal

Make SYRUP the most AI-agent-friendly audio framework available by shipping an official **SYRUP MCP server** (`syrup-mcp`) and auto-generated **`llms.txt` / `llms-full.txt`** published on SYRUP's GitHub Pages documentation site.

## Scope

- **Official `syrup-mcp` Server**:
  - Exposes structured read-only tools for coding agents: search SYRUP module APIs, query DSP building blocks, inspect `@syrup/ui` Web Component props/events, look up platform/plugin format matrices and Linux deps, and validate `Cargo.toml` `[package.metadata.syrup]` manifests.
- **Auto-Generated `llms.txt` & `llms-full.txt`**:
  - Built directly from `docs/`, `docs/adr/`, and rustdoc summaries during the GitHub Pages docs pipeline so every release publishes up-to-date machine-readable indexes alongside the human docs site.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `mcp-server`: Ship a read-only SYRUP MCP server
- `llms-txt-index`: Generate llms.txt and llms-full.txt from the docs
