---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: high
epic: processors-and-hosting
labels: [host, vst3, au, clap]
---

# Built-in preset manager and host preset format interop (.vstpreset, .aupreset, .clap-preset)

## Goal

Ship a first-class, dedicated **`PresetManager`** in `syrup-audio-processors-headless` (separate from raw parameter state trees) with factory/user banks, tagging, A/B compare, and native import/export of DAW preset files.

## Scope

- **Dedicated `PresetManager` API**:
  - Factory vs. user preset directories (per-OS standard paths across Windows, macOS, Linux, iOS, Android), versioned JSON/XML/binary schema migration, metadata (author, category, tags, favorites), search/filter, dirty-state tracking, A/B comparison slots, and undoable preset loads.
- **Host Preset Interop**:
  - Native readers and writers for `.vstpreset` (VST3), `.aupreset` (AU/AUv3 plist), and `.clap-preset` (CLAP preset discovery extension).
- **UI Ready**:
  - Direct bindings for both `<syrup-preset-bar>` (`@syrup/ui`) and native `syrup-gui-basics` preset browser components.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `preset-manager-core`: Build the PresetManager
- `preset-host-formats`: Read and write host preset files
- `preset-browser-ui`: Connect preset browsers to the PresetManager
