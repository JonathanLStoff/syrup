---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [infra, gui]
parent: wasm-audioworklet-target
blocked_by: ['@wasm-audioworklet-runtime', '@cli-bundler-config']
---

# Bundle a plugin for the browser with cargo syrup

**TLDR:** Packages a plugin for the web.

## Scope

Part of `wasm-audioworklet-target`, which holds the full goal and references.

- [ ] `cargo syrup bundle --format wasm` producing an ES module, `.wasm` and worklet loader
- [ ] Embedding in the docs site
- [ ] WebCLAP and WAM host compatibility

## Design questions

❓ **Q1** - **First browser host**: Should plain Web Audio embedding ship first, then WAM, then WebCLAP?

➡️ Yes. Plain embedding is what the docs demos need, and the other two build on it.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
