---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: processors-and-hosting
labels: [host, vst3, au, clap]
parent: preset-manager-interop
blocked_by: ['@preset-manager-core']
---

# Read and write host preset files

**TLDR:** Reads and writes the preset files hosts use.

## Scope

Part of `preset-manager-interop`, which holds the full goal and references.

- [x] `.vstpreset`, `.aupreset` and CLAP preset discovery

## Facts

- CLAP has a preset-discovery extension, not a standard preset file. `.clap-preset` would be a SYRUP-defined file.

## Design questions

❓ **Q1** - **CLAP presets**: Should CLAP preset discovery index the native `.syruppreset` files, dropping a separate `.clap-preset` format?

➡️ Yes. Hosts see the same presets with one less file type.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-29T07:04:00Z · @claude

Works on macOS. .vstpreset and .aupreset round trips keep every value and the extra data; cut and changed files are refused or read without a panic; plutil and plistlib read the .aupreset, and a real Audio Unit loads it and saves it back unchanged. CLAP discovery and preset-load: a test host found and loaded all 9 presets (embedded and user) of Waveshaper Crusher with the exact expected state, and damaged or missing presets are refused with a message. clap-validator 0.4.1 hangs in preset-discovery-crawl and preset-discovery-load: it locks its own mutex twice on the second embedded preset (upstream issue 54, fixed upstream in PR 41), so those two tests need a newer validator. Not tried: a DAW, a VST3 host loading the .vstpreset, Windows and Linux.
