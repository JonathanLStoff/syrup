---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: platforms-cli-ci
labels: [infra]
blocked_by: ['@workspace-crate-layout']
closed: 2026-12-28
---

# Embed binary assets at compile time with syrup-build

**TLDR:** Packs images, fonts and other files into the plugin binary.

## Scope

Part of `platforms-cli-ci`, which holds the full goal and references.

- [x] `build.rs` helper and proc macro equivalent to `BinaryData`: files, SVGs, images and WebView frontend bundles
- [x] No GUI dependency at build time
- [x] Generate metadata for binaries that hold several processors

## Design questions

❓ **Q1** - **Asset compression**: Should embedded assets be stored uncompressed by default, with per-folder compression opt-in?

➡️ Yes. Uncompressed data can be borrowed as `&'static [u8]` with no startup cost. Large web bundles can opt in.

---

❓ **Q2** - **Marking compressed files**: Should compressed files keep their list and get `gz:` before the name, instead of a second list type?

➡️ Yes. Existing code keeps working.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T14:45:08Z · @claude

embed_folder covers files and web bundles. Missing: compression per folder and metadata for binaries with several processors.

## Resolution

### 2026-12-28T18:37:17Z · @issuectl

embed_folder and embed_folder_compressed. The CLI writes moduleinfo.json for binaries with several processors.
