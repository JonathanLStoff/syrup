---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: plugin-format-wrappers
labels: [vst3, clap, au]
blocked_by: ['@audio-processor-trait', '@parameters-state']
closed: 2026-12-28
---

# Build the export macro and PluginDescriptor

**TLDR:** One line that turns a processor into a plugin.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [x] `export_plugin!` and `export_plugins!`
- [x] One descriptor for every format, several processors per binary

## Design questions

❓ **Q1** - **Macro ergonomics for exporting plugins**: Should plugin entrypoints be declared with a single declarative/proc macro (`syrup::export_plugin!(MyPlugin)` and `syrup::export_plugins!(PluginA, PluginB)`) that generates all enabled format ABIs (CLAP, VST3, AU, AUv3, LV2, AAX, VST2, Unity, Standalone) from one metadata struct?

➡️ Yes — single `export_plugin!` / `export_plugins!` macro reading a shared `PluginDescriptor` so authors never write format-specific boilerplate.

---

❓ **Q2** - **Default formats**: Should a plugin build as both CLAP and VST3 unless the developer turns one off?

➡️ Yes. One file then works in most DAWs.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:05:32Z · @issuectl

export_plugin! and export_plugins! make CLAP, VST3 and AAX from one PluginDescriptor. Checked with eight plugins in one binary.
