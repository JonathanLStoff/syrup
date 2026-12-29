---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [docs, infra]
parent: github-pages-docs
blocked_by: ['@docs-site-generator']
---

# Deploy the docs site and API reference to GitHub Pages

**TLDR:** Publishes the documentation website.

## Scope

Part of `github-pages-docs`, which holds the full goal and references.

- [ ] `.github/workflows/docs.yml` using `actions/deploy-pages` on pushes to `main`
- [ ] `cargo doc --workspace --no-deps` output under `/api/`
- [ ] Link checking on pull requests

## Design questions

❓ **Q1** - **Custom domain vs. default GitHub Pages URL**: Should GitHub Pages deploy to the default `https://jonathanlstoff.github.io/syrup/` URL initially, or configure a custom domain `CNAME` right away?

➡️ Start with the default `https://jonathanlstoff.github.io/syrup/` URL (easy to add a custom `CNAME` later).

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
