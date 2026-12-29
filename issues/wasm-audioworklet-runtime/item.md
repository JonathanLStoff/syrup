---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
epic: platforms-cli-ci
labels: [dsp, rt-safety]
parent: wasm-audioworklet-target
blocked_by: ['@wasm-ci-check', '@export-macro-descriptor', '@js-bridge-resources']
---

# Run a SYRUP processor inside an AudioWorklet

**TLDR:** Runs a plugin inside a web page.

## Scope

Part of `wasm-audioworklet-target`, which holds the full goal and references.

- [ ] `format-wasm` backend with a `SharedArrayBuffer` ring buffer for audio and parameters
- [ ] Fallback when `COOP`/`COEP` isolation is missing
- [ ] WebMIDI wired to the MIDI event buffer

## Design questions

❓ **Q1** - **Non-isolated fallback**: When the page is not cross-origin isolated, should parameters and meters fall back to `postMessage`, keeping audio processing inside the worklet?

➡️ Yes. GitHub Pages cannot set the isolation headers itself, so demos there need this path.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
