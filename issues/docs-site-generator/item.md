---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [docs]
parent: github-pages-docs
---

# Build the documentation site from docs/

**TLDR:** Builds the documentation website.

## Scope

Part of `github-pages-docs`, which holds the full goal and references.

- [ ] Render `docs/` and `docs/adr/` with search, syntax highlighting and light/dark themes
- [ ] `make docs` and `make docs-serve`, described in `README.md`
- [ ] `@syrup/ui` previews are added by `syrup-ui-controls` once the components exist

## Design questions

❓ **Q1** - **Documentation site generator**: Should SYRUP use **Astro Starlight** (rich modern UI, search, dark/light mode, and native support for embedding live interactive `@syrup/ui` Web Component demos) or **`mdBook`** (pure Rust, zero Node dependency, simpler prose-only layout)?

➡️ **Astro Starlight** so the docs site looks polished out of the box and can embed live interactive `@syrup/ui` knobs/meters/scopes directly in the guides alongside linked `cargo doc` API reference under `/api/`.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
