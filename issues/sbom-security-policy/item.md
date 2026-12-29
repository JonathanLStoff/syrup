---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: core-events-data
labels: [infra, docs]
parent: security-hardening-sbom-pluginval
blocked_by: ['@workspace-crate-layout']
---

# Add SECURITY.md, SBOM output and dependency checks

**TLDR:** Security policy and a list of what each release contains.

## Scope

Part of `security-hardening-sbom-pluginval`, which holds the full goal and references.

- [x] `SECURITY.md` disclosure policy
- [ ] CycloneDX or SPDX SBOM attached to releases
- [x] `cargo-deny` license and advisory checks

## Design questions

❓ **Q1** - **Reporting channel**: Should `SECURITY.md` direct reports to GitHub private vulnerability reporting, instead of publishing an email address?

➡️ Yes. It is private, and no personal address is published.

---

❓ **Q2** - **SBOM format**: Should the SBOM be CycloneDX, made with `cargo-cyclonedx`?

➡️ Yes. One format is enough until someone asks for SPDX.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Comments

### 2026-12-29T15:56:22Z · @claude

SECURITY.md, deny.toml, make check-dependencies (also a job in checks.yml) and make sbom. The first run found 11 known problems. quick-xml in syrup-core went from 0.38 to 0.41. The others are in code that SYRUP does not reach; deny.toml gives the reason for each, and the fixed versions of zip and time need Rust 1.88. Open: attaching the SBOM is only in release.yml.disabled, because releases are not switched on. The CI job has not run yet. Private vulnerability reporting must be switched on in the GitHub settings of the repository for SECURITY.md to work.
