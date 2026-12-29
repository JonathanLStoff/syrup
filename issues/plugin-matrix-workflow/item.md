---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: platforms-cli-ci
labels: [infra]
parent: makefile-ci-format-os-matrix
blocked_by: ['@format-make-targets']
---

# Add the format by OS GitHub Actions workflow

**TLDR:** Builds plugins for every format and system in CI.

## Scope

Part of `makefile-ci-format-os-matrix`, which holds the full goal and references.

- [x] Matrix over `windows-latest`, `macos-latest` (macOS + iOS) and `ubuntu-latest` (Linux + Android NDK), calling the `Makefile` targets
- [x] Upload the packaged plugins as build artifacts
- [x] Manual dispatch choosing plugin, format and OS, plus release-tag triggers

## Design questions

❓ **Q1** - **GitHub Actions workflow activation**: Existing release CI lives as `.github/workflows/release.yml.disabled`. Should the new format × OS matrix workflow also ship disabled (`.github/workflows/plugin-matrix.yml.disabled`) until the first example plugin compiles, or be active immediately on `workflow_dispatch` only?

➡️ Ship as `.github/workflows/plugin-matrix.yml.disabled` (matching `release.yml.disabled`) so pushes don't burn CI minutes before the first example plugin builds, with instructions to rename to `.yml` when ready.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T19:33:43Z · @claude

Written as plugin-matrix.yml.disabled and only parsed, never run. iOS and Android have no plugin format yet, so they join with AUv3.
