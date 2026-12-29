---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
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

- [ ] `SECURITY.md` disclosure policy
- [ ] CycloneDX or SPDX SBOM attached to releases
- [ ] `cargo-deny` license and advisory checks

## Design questions

❓ **Q1** - **Reporting channel**: Should `SECURITY.md` direct reports to GitHub private vulnerability reporting, instead of publishing an email address?

➡️ Yes. It is private, and no personal address is published.

---

❓ **Q2** - **SBOM format**: Should the SBOM be CycloneDX, made with `cargo-cyclonedx`?

➡️ Yes. One format is enough until someone asks for SPDX.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
