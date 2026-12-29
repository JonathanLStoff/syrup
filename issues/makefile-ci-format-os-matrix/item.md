---
created: 2026-12-23
updated: 2026-12-28
type: story
status: open
priority: high
epic: platforms-cli-ci
labels: [infra, vst3, clap, au]
---

# Add Makefile targets and GitHub Actions matrix for all plugin formats and OSes

## Goal

Add `Makefile` targets to compile and bundle **every plugin format** across **every Tier 1 OS** — verified using SYRUP's example plugins (`examples/plugins/`) — plus a matching **GitHub Actions workflow template** running the full format × OS matrix.

## Scope

- **`Makefile` targets by plugin format** (building `PLUGIN=<name>` or all example plugins):
  - Tier 1: `make build-clap`, `make build-vst3`, `make build-au`, `make build-auv3`, `make build-lv2`, `make build-standalone`, `make build-formats-tier1`.
  - Tier 2 opt-in SDKs: `make build-aax`, `make build-ara`, `make build-vst2`, `make build-unity` (checking required external SDK env vars with clear error messages).
- **`Makefile` targets by OS / target triple** (building example plugins via native toolchains, Docker, or cross-compilers):
  - `make build-windows` (`x86_64`, `x86`, `Arm64`, `Arm64EC`), `make build-macos` (`x86_64`, `Arm64`, universal binary), `make build-linux` (`x86_64`, `aarch64`, X11 + Wayland), `make build-ios` (`aarch64-apple-ios` + AUv3), `make build-android` (`aarch64`/`armv7`/`x86_64` NDK), and `make build-all-os`.
- **GitHub Actions workflow template** (`.github/workflows/plugin-matrix.yml.disabled` or active `.yml`):
  - Matrix across `windows-latest`, `macos-latest` (macOS + iOS cross-build), and `ubuntu-latest` (Linux + Android NDK cross-build), invoking the exact same `Makefile` targets on the example plugins and uploading packaged plugin bundles as build artifacts.
  - Supports manual dispatch (`workflow_dispatch`) to select specific example plugin(s), format(s), or OS targets, plus release-tag triggers.

## Architecture References

- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [docs/platforms.md](../../docs/platforms.md)
- [docs/plugin-formats.md](../../docs/plugin-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `format-make-targets`: Add Makefile targets for every plugin format and OS
- `plugin-matrix-workflow`: Add the format by OS GitHub Actions workflow
