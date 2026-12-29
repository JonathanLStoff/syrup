---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [au]
blocked_by: ['@export-macro-descriptor', '@clap-export']
---

# Export plugins as Audio Units v2

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [ ] macOS `.component` that passes `auval`

## Facts

- Building and running `auval` needs a Mac.

## Design questions

Apple defines the interface, and `auval` decides whether it is right.

❓ **Q1** - **Codes**: Where should the permanent Audio Unit codes come from?

➡️ `Plugin::AU`, which the developer writes, like `Plugin::AAX`. Without it the plugin is not exported as an Audio Unit. Generated codes could clash or change.

---

❓ **Q2** - **Checking**: `auval` sees only installed plugins. Should `cargo syrup validate` install the plugin and leave it there?

➡️ Yes, and it says so.

## Decided

- 2026-12-28, Q1: `Plugin::AU`, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T03:45:36Z · @claude

Written and built on an Apple silicon Mac (macOS 27.2). In a small host that registers the factory in its own process, the compressor and the poly synth pass: rendering in changing block sizes, too large blocks refused, notes, parameters and their text, state saved and restored, foreign state refused, sample rate change, and the web editor opening twice, resizing, and sending edits and gestures. CLAP, LV2 and VST3 still pass the same kind of host. Not done: auval. The first runs did not find the newly installed plugins, and 'auval -a' then stalled while a macOS pop-up was open. Also not tried: a DAW, sidechain, MIDI output, connections between units, Intel, a universal bundle.

### 2026-12-29T05:57:05Z · @claude

auval now passes for all ten example plugins (debug builds, Apple silicon) with no errors or warnings, and 'cargo syrup validate' passes for the compressor. Universal release bundles build and have valid signatures, but auval did not run on the release or Intel builds. Still not tried: a DAW, sidechain, MIDI output, connections between units.
