---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [dsp, rt-safety]
parent: aax-native-bridge-audiosuite
blocked_by: ['@aax-bridge-build', '@clap-export']
---

# Run SYRUP processors as real-time AAX Native

**TLDR:** Runs SYRUP plugins live on Pro Tools tracks.

## Scope

Part of `aax-native-bridge-audiosuite`, which holds the full goal and references.

- [x] `AAX_CEffectParameters` wired to parameters, state, MIDI and latency
- [x] Mono, stereo and surround layouts

## Facts

- The AAX Validator can check built plugins from the command line.
- Unsigned testing needs Pro Tools Developer.

## Design questions

❓ **Q1** - **AAX identifiers**: Should the four-character manufacturer, product and plugin IDs be required in `PluginDescriptor` for AAX builds, never generated?

➡️ Yes. Pro Tools sessions depend on them forever.

---

❓ **Q2** - **Where AAX codes live**: Should they be a compile-time `const AAX` on `Plugin` or fields of `PluginDescriptor`?

➡️ A constant. Wrong characters and duplicate codes are then compile errors.

---

❓ **Q3** - **Bypass**: Should the wrapper save bypass with the plugin's state?

➡️ No. Pro Tools keeps it. Pro Tools gets a bypass button only when the plugin has a bypass parameter.

---

❓ **Q4** - **Long SysEx**: Should SysEx that spans several AAX packets be joined?

➡️ Not yet. It is dropped for now.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T17:02:11Z · @claude

Mono and stereo pass Avid's validator with SDK 2.10; SDK 2.3.2 builds. Surround waits for surround-channel-sets. Not yet run in Pro Tools (aax-pro-tools-check).
