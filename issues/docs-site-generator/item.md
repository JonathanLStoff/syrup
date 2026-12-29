---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: platforms-cli-ci
labels: [docs]
parent: github-pages-docs
---

# Build the documentation site from docs/

**TLDR:** Builds the documentation website.

## Scope

Part of `github-pages-docs`, which holds the full goal and references.

- [x] Render `docs/` and `docs/adr/` with search, syntax highlighting and light/dark themes
- [x] `make docs` and `make docs-serve`, described in `README.md`
- [x] `@syrup/ui` previews are added by `syrup-ui-controls` once the components exist

## Design questions

❓ **Q1** - **Documentation site generator**: Should SYRUP use **Astro Starlight** (rich modern UI, search, dark/light mode, and native support for embedding live interactive `@syrup/ui` Web Component demos) or **`mdBook`** (pure Rust, zero Node dependency, simpler prose-only layout)?

➡️ **Astro Starlight** so the docs site looks polished out of the box and can embed live interactive `@syrup/ui` knobs/meters/scopes directly in the guides alongside linked `cargo doc` API reference under `/api/`.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T06:45:37Z · @claude

The site was built with syrup-website: website/ renders docs/ and docs/adr/ with search, highlighting and both themes, through make docs and make docs-serve. New: the Web Controls page has live controls. website/scripts/docs.mjs adds them from the plugin's own bridge.js and syrup-ui.js, with a stand-in for the host. Checked in a browser at 1280 and 375 pixels. On this Mac make docs stops at the sound, which needs the wasm32-unknown-unknown target; the pages were built with the docs script and astro build.
