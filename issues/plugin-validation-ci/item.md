---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: core-events-data
labels: [infra, rt-safety, vst3, clap]
parent: security-hardening-sbom-pluginval
blocked_by: ['@clap-export', '@vst3-export', '@rt-alloc-guard', '@example-compressor-ui']
---

# Run pluginval and clap-validator on the example plugins

**TLDR:** Runs the official plugin validators in CI.

## Scope

Part of `security-hardening-sbom-pluginval`, which holds the full goal and references.

- [x] `make validate-plugins` with `pluginval --strictness-level 10 --rtcheck` and `clap-validator`
- [ ] Windows, macOS and Linux

## Design questions

❓ **Q1** - **CI strictness for `pluginval --rtcheck`**: Should SYRUP's CI fail the build if any example plugin triggers a heap allocation or mutex lock inside `process_block` under `pluginval --rtcheck` / `assert_no_rt_allocs`?

➡️ Yes — enforce zero allocations and zero locks in `process_block` as a hard CI gate on all example plugins.

---

❓ **Q2** - **Memory check**: Should validation use debug builds, so that SYRUP itself reports memory use on the audio thread?

➡️ Yes. This works on Windows too, where pluginval has no such check.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T19:33:43Z · @claude

make validate-plugins passes on Windows and in Ubuntu (WSL with Xvfb): clap-validator 0.4.1 and pluginval 1.0.4 at strictness 10. A deliberate allocation makes both fail. pluginval 1.0.4 has no --rtcheck on Windows, so SYRUP's own memory check does that part. The workflow job has not run on GitHub, and nothing ran on macOS.
