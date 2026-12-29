---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [host]
parent: preset-manager-interop
blocked_by: ['@parameters-state', '@core-json-xml']
closed: 2026-12-28
---

# Build the PresetManager

**TLDR:** Saves, finds and compares presets.

## Scope

Part of `preset-manager-interop`, which holds the full goal and references.

- [x] Factory and user folders per OS, metadata, tags, favorites and search
- [x] Schema migration, changed-state tracking, A/B compare, undoable loads

## Design questions

❓ **Q1** - **Default SYRUP preset file format**: Should SYRUP's native preset format be human-readable UTF-8 JSON (`.syruppreset`, versioned with schema migration hooks) with optional compact binary/chunk export for host state blobs?

➡️ Yes — versioned UTF-8 JSON (`.syruppreset`) on disk for easy diffing, sharing, and debugging, with fast binary/chunk serialization for DAW project state.

---

❓ **Q2** - **Factory presets**: Should factory presets be read-only, with edits saved as a user copy?

➡️ Yes. An update can then replace factory presets without losing user work.

---

❓ **Q3** - **User preset folder**: Should user presets go in `Documents/<vendor>/<plugin>/Presets` on Windows, `~/Library/Audio/Presets` on macOS and `~/.local/share` on Linux?

➡️ Yes. People can find, copy and back them up easily.

---

❓ **Q4** - **What a preset leaves alone**: Should loading a preset leave bypass as it is, and return parameters that the preset does not mention to their defaults?

➡️ Yes. Presets then sound the same every time and never switch the plugin off.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
- 2026-12-28, Q3: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q4: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T14:49:02Z · @issuectl

Shipped PresetManager with factory and user presets, search, favorites, preset upgrades, changed state, A/B compare and undo. Checked with a throwaway program on Windows, including damaged files, foreign presets and hostile names.
