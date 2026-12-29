---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: high
epic: plugin-format-wrappers
labels: [vst3]
blocked_by: ['@export-macro-descriptor', '@clap-export']
---

# Export plugins as VST3

**TLDR:** Builds VST3 plugins.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [x] Component and controller split, `moduleinfo.json`
- [ ] Windows, macOS and Linux

## Facts

- `atome` already uses the `vst3` 0.3 crate for hosting.

## Design questions

❓ **Q1** - **VST3 ABI implementation strategy**: Should default VST3 export use pure-Rust COM bindings (zero C++ toolchain required out of the box) while supporting an optional C++ SDK path (`SYRUP_CUSTOM_VST3_SDK`) when custom Steinberg SDK builds are requested?

➡️ Yes — pure-Rust VST3 COM ABI by default (zero C++ compiler needed) with opt-in `SYRUP_CUSTOM_VST3_SDK` support.

---

❓ **Q2** - **One object or two**: Should the audio and control parts be one object instead of the two the scope names?

➡️ Yes. VST3 allows it, the official validator passes, and plugins need no messages between two halves. Hosts that run the halves on different computers cannot do so.

---

❓ **Q3** - **MIDI controllers**: Should MIDI controllers such as the mod wheel reach the plugin through hidden VST3 parameters?

➡️ Yes. VST3 sends controllers no other way.

---

❓ **Q4** - **Module info**: Should `cargo syrup bundle` write `moduleinfo.json` from the built plugin, and leave it out when this computer cannot load the plugin?

➡️ Yes. The file then always matches the plugin, and hosts work without it.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T07:18:18Z · @claude

Component and controller are one object, as VST3 allows. Steinberg's validator passes 94 of 94 on Windows. Missing: the split, moduleinfo.json, SysEx, and runs on macOS and Linux.

### 2026-12-28T18:05:31Z · @claude

moduleinfo.json, SysEx, 64-bit audio, note expressions and the host menu are in. Steinberg's validator passes 376 of 376 on Windows x64, and moduleinfotool accepts the file. Builds are checked for Windows ARM64, macOS ARM64 and Linux. Not yet run on macOS or in a DAW.

### 2026-12-29T03:31:38Z · @claude

macOS 27.2 on Apple silicon, debug build, checked in a small test host built on SYRUP's own hosting: the Compressor and Poly Synth load, give finite sound for 200 blocks, follow a parameter change, restore saved state, and open and close their web editors, also with CLAP, VST3 and LV2 copies loaded in one process. Not run: Steinberg's validator and pluginval (not installed here), a real DAW.

### 2026-12-29T05:57:05Z · @claude

macOS: pluginval 1.0.4 at strictness 10 passes for all ten example plugins, as debug builds and as universal release builds, on Apple silicon and as Intel code through Rosetta.
