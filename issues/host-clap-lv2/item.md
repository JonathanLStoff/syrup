---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: testing
priority: high
epic: processors-and-hosting
labels: [host, clap]
blocked_by: ['@plugin-format-manager']
---

# Add CLAP and LV2 hosting to atome

**TLDR:** Loads CLAP and LV2 plugins, in atome.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [x] Scan, load, process, parameters, state and editors for both

## Design questions

❓ **Q1** - **Upstreaming CLAP & LV2 hosting into `atome`**: `atome` already hosts VST3, AU, and AUv3. Should CLAP, LV2, LADSPA, and VST2 host backends be added upstream in `atome::plugins` so SYRUP wraps a single unified `atome` host layer?

➡️ Yes — upstream CLAP, LV2, LADSPA, and opt-in VST2 hosting into `atome::plugins`, and layer SYRUP's `AudioPluginInstance`, graph, and ARA/editor extensions on top.

---

❓ **Q2** - **Longest LV2 block**: Some LV2 plugins have fixed buffers of 8192 frames and crash on longer blocks. Should longer blocks be split, or passed on whole?

➡️ Split them at 8192 frames. No plugin notices, and offline rendering stays safe.

---

❓ **Q3** - **LV2 features**: Should a plugin that requires an LV2 feature this host lacks still be opened?

➡️ No. Refuse it and name the feature in the error, because running it could crash the program.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T20:15:36Z · @claude

CLAP is done in atome 0.8.23 on Windows, macOS and Linux. It was checked only with SYRUP's own CLAP plugins. LV2, LADSPA and VST2 remain.

### 2026-12-29T02:26:18Z · @claude

LV2 is done in atome 0.8.24 and SYRUP's feature hosting-lv2. On Ubuntu 26.04, 495 LV2 plugins from other makers (LSP, x42, Zam, Dragonfly, MDA, SWH) opened, played, saved and reloaded without a crash, and five of their editors opened, reopened and sent edits. Two did not load because their Ubuntu packages miss a library link. ZamEQ2 gives invalid sound at its default settings through a fault of its own. On Windows only SYRUP's own LV2 plugins were tried. Left: a run on a Mac, and CLAP plugins from other makers.
