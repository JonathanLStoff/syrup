---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: plugin-format-wrappers
labels: [infra]
blocked_by: ['@export-macro-descriptor', '@clap-export']
---

# Export plugins as VST2

**TLDR:** Builds VST2 plugins under your signed license.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [ ] `format-vst2` with `SYRUP_VST2_SDK_PATH`

## Facts

- New VST2 plugins may only be distributed by developers with an existing Steinberg VST2 license.

## Design questions

❓ **Q1** - **Go ahead**: Do you hold a signed VST2 license, so this ticket should stay active?

➡️ Yes. If not, move it to `deferred`.

## Decided

- 2026-12-28, Q1: yes. The owner holds a signed Steinberg VST2 license.
