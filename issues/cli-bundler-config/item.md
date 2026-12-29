---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: high
epic: platforms-cli-ci
labels: [infra]
blocked_by: ['@workspace-crate-layout']
---

# Build the cargo syrup bundler and its configuration

**TLDR:** One command that packages a plugin for every format.

## Scope

Part of `platforms-cli-ci`, which holds the full goal and references.

- [ ] `cargo syrup bundle` producing `.vst3`, `.clap`, `.component`, `.appex`, `.lv2`, `.aaxplugin`, Unity and Standalone bundles
- [ ] Tauri v2 desktop, iOS and Android packaging for Standalone
- [ ] Each format is enabled as its export ticket lands; no format is listed before it works

## Design questions

❓ **Q1** - **CLI packaging config format**: Should `syrup-cli` read plugin bundle metadata (bundle ID, vendor, categories, format list, icons, macOS/iOS entitlements) from `[package.metadata.syrup]` in `Cargo.toml` rather than a separate project file?

➡️ Yes — store all bundle metadata in `[package.metadata.syrup]` inside `Cargo.toml` so Cargo remains the single source of truth.

---

❓ **Q2** - **Install destination**: Should `cargo syrup bundle` write only to `target/bundled/`, with an explicit `--install` flag to copy into the system plugin folders?

➡️ Yes. A build should not change what a DAW loads unless asked.

---

❓ **Q3** - **One VST3 for several processors**: Should `cargo syrup bundle` put x86 and ARM64 for one system into a single VST3, and make one CLAP file for each?

➡️ Yes. VST3 bundles are made for this. CLAP has no such bundle on Windows and Linux.

---

❓ **Q4** - **Per-user install**: Should `--install` use the plugin folders of the current user instead of the shared system folders?

➡️ Yes. It needs no administrator rights, and DAWs that follow the CLAP and VST3 rules look there.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:45:08Z · @claude

bundle creates CLAP and VST3 and was run on Windows (x64 with ARM64) and Ubuntu. --install was run on Ubuntu only. macOS bundles were not run. Missing: every format that has no exporter yet, and the Tauri packaging.
