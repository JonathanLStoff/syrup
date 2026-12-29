---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [docs]
parent: syrup-mcp-and-llms-txt
blocked_by: ['@docs-pages-deploy']
---

# Generate llms.txt and llms-full.txt from the docs

## Scope

Part of `syrup-mcp-and-llms-txt`, which holds the full goal and references.

- [ ] Build both files from `docs/`, `docs/adr/` and rustdoc summaries in the docs pipeline
- [ ] Publish them at the root of the docs site on every release

## Design questions

None: the contents and publishing route are set by the scope above.
