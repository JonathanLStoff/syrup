---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: core-events-data
labels: [core, infra, rt-safety]
---

# Parser security hardening, Zip64, SECURITY.md, SBOM generation, and automated pluginval CI

## Goal

Bake production security, supply-chain transparency, and automated DAW stress-testing into SYRUP from the start: **parser hardening**, **Zip64**, **`SECURITY.md` + SBOM**, and automated **`pluginval` / `clap-validator`** CI gates.

## Scope

- **Parser & Archive Security Hardening**:
  - **Zip64** support plus strict symlink & path-traversal confinement on archive extraction (`syrup-core`).
  - XML entity-expansion / billion-laughs limits, malformed `ValueTree` & OSC packet bounds validation, and hardened malformed audio file parsing across WAV/AIFF/FLAC/MP3/Vorbis/Opus (`syrup-audio-formats`, `syrup-osc`, `syrup-data-structures`).
  - `cargo-fuzz` / fuzzing targets for untrusted file, network, and preset parsers.
- **Supply-Chain & Security Policy**:
  - Repository `SECURITY.md` vulnerability disclosure policy.
  - Automated **SBOM** generation (`CycloneDX` / `SPDX` via `cargo-cyclonedx` or `cargo-sbom`) attached to releases and CI artifacts, plus `cargo-deny` license/advisory checks.
- **Automated Plugin Validation (`Makefile` & CI)**:
  - `make validate-plugins` running **`pluginval`** (including `--strictness-level 10` and `--rtcheck` — passing WITH mutex/allocation checks enabled!) and **`clap-validator`** against SYRUP's example plugins on Windows, macOS, and Linux.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `parser-hardening`: Bound every parser that reads untrusted data
- `archive-hardening`: Add Zip64 and safe archive extraction
- `fuzz-targets`: Fuzz the file, network and preset parsers
- `sbom-security-policy`: Add SECURITY.md, SBOM output and dependency checks
- `plugin-validation-ci`: Run pluginval and clap-validator on the example plugins
