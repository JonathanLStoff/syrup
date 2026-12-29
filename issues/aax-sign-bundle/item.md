---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [infra]
parent: aax-eden-fast-track
blocked_by: ['@aax-setup-doctor', '@cli-code-signing']
---

# Build and sign AAX bundles in one command

**TLDR:** Signs Pro Tools plugins with PACE in one command.

## Scope

Part of `aax-eden-fast-track`, which holds the full goal and references.

- [x] `cargo syrup bundle --format aax --sign` with `wraptool sign` and `verify`
- [x] Direct credentials and wrap-config modes
- [x] GitHub Actions secrets example

## Facts

- Retail Pro Tools loads only signed plugins. Pro Tools Developer loads unsigned ones.
- The installed `wraptool` is v5. Whether its signatures work with this Pro Tools has not been checked.

## Design questions

❓ **Q1** - **Default signing mode & ILM credential flow**: Should `cargo syrup bundle --format aax --sign` default to relying on the active iLok License Manager session (no `--account`/`--password` flags passed unless explicit CI env vars `SYRUP_PACE_ACCOUNT`/`SYRUP_PACE_PASSWORD` are set), and support both `--wcguid` and `--customernumber`/`--customername`/`--productname`?

➡️ Yes — omit `--account`/`--password` locally so ILM/OS secure storage handles auth seamlessly, read env vars only in CI, and support both `--wcguid` and direct company credentials (`--customernumber` + `--customername` + `--productname`).

---

❓ **Q2** - **Unsigned Pro Tools Developer Build mode**: Should `cargo syrup bundle --format aax` default to unsigned `.aaxplugin` bundles for fast local testing in Pro Tools Developer Build, and run PACE Eden `wraptool` when `--sign` is passed?

➡️ Yes — unsigned by default for rapid local Pro Tools Developer Build iteration, with `--sign` invoking PACE Eden `wraptool sign` + `wraptool verify` for release/retail Pro Tools builds.

---

❓ **Q3** - **Other formats**: Should `--sign` also sign CLAP and VST3 bundles now?

➡️ Only AAX for now. `cli-code-signing` covers the others.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T17:02:12Z · @claude

Sign and verify were only run against a stand-in wraptool. --allowsigningservice is passed with account credentials. The real signing check is in aax-pro-tools-check.
