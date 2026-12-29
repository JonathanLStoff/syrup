---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [infra]
blocked_by: ['@export-macro-descriptor', '@clap-export']
---

# Export plugins as LV2

**TLDR:** Builds LV2 plugins.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [x] Generated TTL manifests
- [x] Windows, macOS and Linux

## Design questions

❓ **Q1** - **TTL generation**: Should `cargo syrup bundle` generate the TTL files by loading the built plugin?

➡️ Yes. The manifest then always matches the binary.

---

❓ **Q2** - **Plugin names**: Should a plugin be named `urn:syrup:<id>` in LV2?

➡️ Yes. It needs no web address and never changes when the company site moves.

---

❓ **Q3** - **Parameters**: Should parameters be control ports, not patch messages?

➡️ Yes. Every LV2 host can automate control ports, and few support patch messages.

---

❓ **Q4** - **Layouts**: Should each other channel layout be a plugin of its own?

➡️ Yes. LV2 ports are fixed, so a host cannot change them.

---

❓ **Q5** - **Window access**: Should the window need the `instance-access` feature?

➡️ Yes. Meters, presets and web windows read the plugin directly. Hosts without it show their own controls.

---

❓ **Q6** - **C interface**: Should SYRUP describe the LV2 interface itself, without the `lv2` crates?

➡️ Yes. It is a few small structs, and the crates add their own plugin model.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q5: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q6: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T02:04:18Z · @claude

Checked on Windows x86-64 and Linux x86-64: description files have no errors in sord_validate with the LV2 1.18.10 schemas; lv2ls, lv2info, lv2bench and jalv (GTK window, knob drag) load the plugins on Ubuntu 26.04; a small test host checked sound, long blocks, MIDI timing, sysex, worker restarts, state and native and web windows. Not run: macOS, Ardour, Reaper, Carla, and web windows on Linux.
