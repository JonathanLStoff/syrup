---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: high
labels: [infra]
---

# Unified 5-Platform Infrastructure, syrup-cli Bundler & CI Matrix

## Goal

Build SYRUP's Rust-native build, asset-embedding, plugin-bundling, and multi-OS CI/verification infrastructure (`syrup-cli`, `syrup-build`, workspace crate layout, Linux Wayland/X11 & mobile targets) so one codebase builds and packages cleanly across Windows, macOS, Linux, iOS, and Android.

## Scope

- **Workspace & Toolchain**: Rust Edition 2024 (MSRV 1.85+), `#![forbid(unsafe_code)]` lint enforcement on safe crates, modular `syrup-*` workspace crates and umbrella `syrup` feature routing.
- **`syrup-build`**: Headless `build.rs` and proc-macro helpers for compile-time binary asset embedding (`BinaryData` equivalent, SVG/image/WebView frontend bundles with zero GUI build dependencies) and multi-processor plugin metadata generation.
- **`syrup-cli` (`cargo syrup`)**: Single-command packaging and code-signing hooks for:
  - `.vst3`, `.clap`, `.component` (AU), `.appex` (AUv3 macOS + iOS), `.lv2`, `.aaxplugin`, Unity native plugins, and Standalone apps (including Tauri v2 desktop + iOS + Android mobile targets).
- **Linux X11 + Wayland & Multi-OS CI Matrix**:
  - Verify Linux X11 and native Wayland builds against `docs/linux-dependencies.md`.
  - Extend `atome`'s Docker/cross-build harness (Debian, Ubuntu, Fedora, Alpine with null ALSA, Windows/Wine, Android NDK, macOS + iOS) and activate `.github/workflows/` CI checks.

## Architecture References

- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [ADR-0003](../../docs/adr/0003-graphics-webview-dsp-and-tooling.md)
- [docs/platforms.md](../../docs/platforms.md)
- [docs/linux-dependencies.md](../../docs/linux-dependencies.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `workspace-crate-layout`: Create the syrup-* workspace crates and umbrella feature routing
- `binary-asset-embedding`: Embed binary assets at compile time with syrup-build
- `cli-bundler-config`: Build the cargo syrup bundler and its configuration
- `cli-code-signing`: Sign and notarize bundles from cargo syrup
- `ci-platform-matrix`: Check every crate on all five platforms in CI
