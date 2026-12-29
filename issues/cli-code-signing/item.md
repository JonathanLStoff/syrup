---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [infra]
blocked_by: ['@cli-bundler-config']
---

# Sign and notarize bundles from cargo syrup

**TLDR:** Signs and notarizes plugins so systems trust them.

## Scope

Part of `platforms-cli-ci`, which holds the full goal and references.

- [ ] Ad-hoc, Developer ID and Authenticode signing
- [ ] macOS notarization and stapling
- [ ] iOS entitlements and provisioning

## Facts

- Developer ID signing, notarization and iOS provisioning need an Apple Developer account and a Mac.

## Design questions

❓ **Q1** - **Code signing & notarization hooks**: Should `syrup-cli` support opt-in ad-hoc signing by default (for local DAW testing on Apple Silicon/AUv3) plus environment-driven Developer ID / Authenticode signing for release builds?

➡️ Yes — ad-hoc sign local macOS/iOS bundles by default so DAWs load dev builds immediately, with full signing flags for CI releases.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
