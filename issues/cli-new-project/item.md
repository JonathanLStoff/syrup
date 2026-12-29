---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: platforms-cli-ci
closed: 2026-12-28
---

# Add cargo syrup new with a React template

**TLDR:** One command that creates a working plugin with a React window.

## Scope

- [x] `cargo syrup new <name>` writes a Rust plugin with a React and TypeScript window
- [x] The window reloads live in debug builds and is built into the plugin in release builds
- [x] The new project builds and passes both plugin validators

## Facts

- ADR-0004 makes React the default for templates.
- `@syrup/ui` is not on npm yet, so the template carries the small files it needs.

## Design questions

❓ **Q1** - **Build tool**: Should the template use Vite with TypeScript?

➡️ Yes. It is Tauri's default for React too, so standalone apps can share the project.

---

❓ **Q2** - **Where SYRUP comes from**: Should new projects use the SYRUP repository on GitHub until SYRUP is on crates.io, with `--syrup-path` for a local copy?

➡️ Yes. It needs no published release.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:45:08Z · @issuectl

Shipped cargo syrup new. On Windows the project it creates passed the VST3 validator (47 of 47) and clap-validator (32 passed, 0 failed), and its React window worked with embedded files and with live reload.
