---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [dsp, vst3, clap]
parent: sample-accurate-automation-polymod
blocked_by: ['@parameters-state']
closed: 2026-12-28
---

# Add the derive(Params) macro

**TLDR:** Declares plugin parameters with one line on a struct.

## Scope

Part of `sample-accurate-automation-polymod`, which holds the full goal and references.

- [x] `f32`, `f64`, `i32`, `bool` and enum parameters owned by the processor
- [x] Groups, UI-only parameters, host context menus
- [x] Fixed VST3 and CLAP plugin and parameter IDs

## Design questions

❓ **Q1** - **Missing ID**: Should the macro refuse to compile when a parameter has no explicit ID, instead of using the field name?

➡️ Yes. Renaming a field would otherwise break saved sessions.

---

❓ **Q2** - **Host menus**: Should the web controls open the host's menu on a right click without any code by the author?

➡️ Yes. Players expect it, and an author can still call it by hand.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:05:31Z · @issuectl

derive(Params) and derive(ParamChoice), groups, nesting, interface-only parameters and the host's menu for CLAP and VST3.
