---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: plugin-format-wrappers
labels: [dsp]
blocked_by: ['@export-macro-descriptor', '@clap-export']
---

# Export plugins for Unity

**TLDR:** Builds plugins for Unity.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [ ] `format-unity` native audio plugin
- [ ] Parameters shown in the Unity mixer

## Design questions

❓ **Q1** - **Custom Unity UI**: Should the first version use Unity's own parameter sliders, without the plugin's editor?

➡️ Yes. It covers mixer use, and a custom inspector can come later.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
