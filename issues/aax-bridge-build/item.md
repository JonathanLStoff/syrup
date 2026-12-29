---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [infra]
parent: aax-native-bridge-audiosuite
blocked_by: ['@export-macro-descriptor', '@cli-bundler-config']
---

# Compile the AAX bridge against a local SDK

**TLDR:** Lets SYRUP build Pro Tools plugins using the AAX SDK on your PC.

## Scope

Part of `aax-native-bridge-audiosuite`, which holds the full goal and references.

- [x] `build.rs` finds `SYRUP_AAX_SDK_PATH` and compiles the AAX library plus `syrup_aax_bridge.cpp` with `cc`, no CMake
- [x] Version guards on `AAX_SDK_VERSION` and `AAX_SDK_CURRENT_REVISION`
- [x] Exact Windows and macOS `.aaxplugin` layouts from the parent ticket
- [x] No Avid file enters the repository

## Facts

- AAX SDK 2.10.0 has `AAX_SDK_VERSION` `0x020A` and revision `20210000`. The SDK stays outside this repository.
- An older SDK is extracted at the owner's local SDK folder. It is version 2.3.2: `AAX_SDK_VERSION` is `0x0203` and the revision is `14017972`, not the `2MMmmrrr` form used by 2.10.
- Library sources (`Libs/AAXLibrary/source`), ACF sources and the `DemoDelay_HostProcessor` example are present in 2.3.2. The 2.10 zip has 46 library source files and the same example. Visual Studio 2019 (MSVC 14.29) is installed.

## Design questions

❓ **Q1** - **First SDK target**: Should the bridge target SDK 2.10 first, with a compile check against the local 2.3.2 SDK for older setups?

➡️ Yes. Every feature in the parent ticket is then available from the start, and 2.3.2 proves the version guards work.

---

❓ **Q2** - **Own bridge or Avid's helper classes**: Should the bridge copy Avid's sample wrapper or be written from scratch against the public interfaces?

➡️ From scratch. No Avid code then enters the repository.

---

❓ **Q3** - **Building without the SDK**: What happens when the `aax` feature is on but no SDK is set?

➡️ The build of the plugin stops with an error that names the setting. A silent gap would only show up in Pro Tools.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-29T06:44:32Z · @claude

macOS: all ten examples that existed before today build as AAX with SDK 2.10.0, as debug and as universal release bundles, without warnings. The Compressor also builds with SDK 2.9.0, and make lint passes with the SDK set. Not run: Avid's validator for Mac (DigiShell, 2022) is unsigned and macOS does not let it start, and Pro Tools is not installed.
