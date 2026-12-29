---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
blocked_by: ['@aax-pro-tools-check']
---

# Open the host's parameter menu and modifier clicks in Pro Tools

## Description

**TLDR:** Let Pro Tools handle right clicks and modifier clicks on a control, for its automation menu.

In `crates/syrup-audio-plugin-client/src/aax/instance.rs` the editor's host has no `show_menu`, so it answers that there is no menu. The AAX view container can take over mouse events for a parameter.

## Scope

- [ ] Pass right clicks and modifier clicks on a control to the AAX view container
- [ ] Follow the plugin's own mouse handling when the container does not take the event

## Design questions

❓ **Q1** - **Shortcuts of Pro Tools**: Should the shortcuts of Pro Tools win over those of the plugin on a parameter control?

➡️ Yes. Users of Pro Tools expect the same clicks in every plugin.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
