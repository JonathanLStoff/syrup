---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: high
epic: plugin-format-wrappers
labels: [clap]
blocked_by: ['@export-macro-descriptor']
---

# Export plugins as CLAP

**TLDR:** Builds CLAP plugins.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [ ] Windows, macOS and Linux
- [x] Note expressions, polyphonic modulation events, thread pool, state, latency and GUI embedding

## Design questions

❓ **Q1** - **CLAP first**: Should CLAP be the first format finished, setting the pattern for the rest?

➡️ Yes. It is the simplest C interface and can be validated on this PC.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.

## Comments

### 2026-12-28T07:18:18Z · @claude

The official clap-validator passes with 0 failures on Windows. Missing: note expressions, polyphonic modulation, thread pool, GUI, and runs on macOS and Linux.

### 2026-12-28T18:05:31Z · @claude

Note expressions, note modulation, note ends, SysEx, voice info, the thread pool and the host menu are in. clap-validator: 240 passed, 0 failed, 63 skipped on Windows x64. Builds are checked for Windows ARM64, macOS ARM64 and Linux. Not yet run on macOS or in a DAW.

### 2026-12-29T03:31:38Z · @claude

macOS 27.2 on Apple silicon, debug build, checked in a small test host built on SYRUP's own hosting: the Compressor and Poly Synth load, give finite sound for 200 blocks, follow a parameter change, restore saved state, and open and close their web editors, also with CLAP, VST3 and LV2 copies loaded in one process. Not run: clap-validator (not installed here), a real DAW.

### 2026-12-29T05:57:05Z · @claude

macOS: clap-validator 0.4.1 passes for all ten example plugins, as debug builds and as universal release builds, on Apple silicon and as Intel code through Rosetta. No failures. One denormal timing warning for Reverb on a busy computer did not come back in four runs.
