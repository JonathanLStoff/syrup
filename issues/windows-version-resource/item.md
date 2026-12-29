---
created: 2026-12-28
updated: 2026-12-28
type: improvement
status: done
priority: normal
closed: 2026-12-28
---

# Stamp version details into Windows plugins

## Description

Avid's audio engine logs that our AAX binary has no Windows version resource, and Explorer shows no version for any plugin that SYRUP bundles. Company, product, version and description already exist in `Cargo.toml` and `PluginDescriptor`.

## Design questions

❓ **Q1** - **Where the resource is made**: Should `cargo syrup bundle` write it into the finished file, or should `syrup-build` compile it from `build.rs`?

➡️ `cargo syrup bundle`, because existing plugins then get it without changing their `build.rs`, and it must happen before signing.

---

❓ **Q2** - **Company name**: Where does the company name come from?

➡️ `vendor` in `[package.metadata.syrup]`, which `cargo syrup new` fills in. Without it the field is left out, because Cargo's `authors` can hold private email addresses.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T17:04:37Z · @issuectl

cargo syrup bundle writes company, product, version and description into Windows CLAP, VST3 and AAX files. A resource that the plugin brought itself is kept. Windows shows the details, and the CLAP, VST3 and AAX validators pass.
