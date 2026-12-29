---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: high
epic: platforms-cli-ci
labels: [infra, vst3, clap, au]
parent: makefile-ci-format-os-matrix
blocked_by: ['@cli-bundler-config', '@clap-export', '@example-workspace-scaffold']
---

# Add Makefile targets for every plugin format and OS

**TLDR:** Make commands for every plugin format and system.

## Scope

Part of `makefile-ci-format-os-matrix`, which holds the full goal and references.

- [ ] Tier 1: `build-clap`, `build-vst3`, `build-au`, `build-auv3`, `build-lv2`, `build-standalone`, `build-formats-tier1`
- [ ] Tier 2: `build-aax`, `build-ara`, `build-vst2`, `build-unity`, each checking its SDK path and failing with a clear message
- [ ] By OS: `build-windows` (x86_64, x86, Arm64, Arm64EC), `build-macos` (x86_64, Arm64, universal), `build-linux` (x86_64, aarch64, X11 + Wayland), `build-ios`, `build-android`, `build-all-os`
- [ ] Add each target when its format works, not before

## Design questions

❓ **Q1** - **Default plugin selection in `Makefile` targets**: When running e.g. `make build-vst3` without `PLUGIN=...`, should it build all example plugins in `examples/plugins/` by default (with `PLUGIN=compressor` to target a single one)?

➡️ Yes — default to all example plugins when `PLUGIN` is unset, and allow `PLUGIN=<name>` to build a single example quickly.

---

❓ **Q2** - **Formats without a target yet**: Should `make build-au`, `build-lv2` and the other missing formats be added together with the export of each format?

➡️ Yes. A target that cannot work would only confuse.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T19:33:43Z · @claude

Works: examples, build-clap, build-vst3, build-aax, build-standalone, build-formats-tier1, build-windows (4 processors), build-linux, build-macos (not run). Missing until their export exists: AU, AUv3, LV2, ARA, VST2, Unity, iOS, Android.
