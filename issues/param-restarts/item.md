---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: normal
closed: 2026-12-28
---

# Restart a plugin when a setting changes its latency

## Description

**TLDR:** Oversampling and lookahead switches change the latency. Hosts must stop and prepare the plugin again, and nothing told them to.

## Scope

- [x] `ParamSpec::restarts()` and `#[param(restarts)]`
- [x] CLAP asks for a restart, VST3 reports a latency change, AAX and the app prepare the processor again
- [x] No restart without a change, or while the plugin is off

## Design questions

❓ **Q1** - **Automation**: Should hosts be unable to automate a parameter that restarts the plugin?

➡️ Yes. Each change interrupts the sound for a moment.

---

❓ **Q2** - **AAX**: Pro Tools has no restart request. Should SYRUP prepare the same processor again and play silence until it is ready?

➡️ Yes. The audio thread never waits, and plugins need no extra code.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T19:42:46Z · @issuectl

Measured in CLAP and VST3 with a small host: the latency follows after the restart, and only a real change asks. The AAX validator passes, but the change was not tried in Pro Tools. In the app, the new value takes effect within half a second.
