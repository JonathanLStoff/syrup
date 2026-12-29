---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: processors-and-hosting
labels: [host]
blocked_by: ['@plugin-format-manager']
---

# Add opt-in VST2 and LADSPA hosting

**TLDR:** Loads old VST2 and LADSPA plugins.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [ ] `host-vst2` with a user-supplied SDK path
- [ ] `host-ladspa` with an optional include path

## Facts

- Steinberg no longer licenses the VST2 SDK to new developers. No VST2 header was found in the owner's SDK folder or Downloads on the owner's PC.

## Design questions

❓ **Q1** - **VST2 license**: Do you hold a signed VST2 license, so this work can go ahead against your SDK copy?

➡️ Yes. If not, defer the VST2 half and ship LADSPA alone.

## Decided

- 2026-12-28, Q1: yes. The owner holds a signed Steinberg VST2 license.
