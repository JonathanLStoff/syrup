---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
closed: 2026-12-28
---

# Let one plugin support several channel layouts

## Description

`PluginDescriptor::layout` holds one fixed layout. Users expect one plugin to work on mono, stereo and surround tracks. `setBusArrangements` (VST3) accepts only that layout, CLAP has no `audio-ports-config`, and AAX describes one component. AAX needs a separate native and AudioSuite code for each layout.

## Design questions

❓ **Q1** - **How a plugin lists its layouts**: Should it list every layout it supports, or answer yes or no for any layout that a host proposes?

➡️ List them. AAX and CLAP need the full list before an instance exists, and a list also answers VST3.

---

❓ **Q2** - **AAX codes**: AAX needs its own codes for each layout. Should SYRUP derive them from the first code or should the plugin name each one?

➡️ Name each one. Sessions depend on them forever, so they must not change when the list changes.

---

❓ **Q3** - **Changing layouts while playing**: May a host change the layout of a running plugin?

➡️ No. VST3 and CLAP hosts stop the plugin first, and SYRUP refuses a CLAP change while it is active.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T17:29:00Z · @issuectl

PluginDescriptor::other_layouts lists more layouts. VST3 hosts choose with setBusArrangements, CLAP hosts with audio-ports-config, and AAX describes a component with its own codes for each. A test plugin with mono, mono to stereo, stereo and 7.1.4 passes all three validators, and Avid's data model creates exactly those four.
