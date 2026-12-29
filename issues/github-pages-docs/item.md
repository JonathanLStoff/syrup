---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: normal
epic: platforms-cli-ci
labels: [infra, docs]
---

# Build pretty documentation site hosted on GitHub Pages

## Goal

Build and deploy a clean, attractive static documentation site from `docs/` (including architecture guides, 24-module reference, platform/format matrices, ADRs, API docs, and `@syrup/ui` component demos) automatically published via **GitHub Pages** on pushes to `main`.

## Scope

- Select and configure a static documentation generator (e.g., `mdBook`, Starlight/Astro, or VitePress) that renders `docs/` and `docs/adr/` with search, syntax highlighting, dark/light theme, and interactive `@syrup/ui` previews.
- Integrate `cargo doc --workspace --no-deps` rustdoc output under `/api/` alongside the prose guides.
- Add a GitHub Actions workflow (`.github/workflows/docs.yml`) deploying to GitHub Pages (`actions/deploy-pages`) with link checking on PRs.
- Document local preview commands in `Makefile` (`make docs`, `make docs-serve`) and `README.md`.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `docs-site-generator`: Build the documentation site from docs/
- `docs-pages-deploy`: Deploy the docs site and API reference to GitHub Pages
