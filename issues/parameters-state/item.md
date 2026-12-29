---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: done
priority: high
epic: processors-and-hosting
labels: [host, rt-safety]
blocked_by: ['@audio-processor-trait', '@value-tree']
closed: 2026-12-28
---

# Build parameters and the parameter store

**TLDR:** Plugin parameters, automation and saved values.

## Scope

Part of `processors-and-hosting`, which holds the full goal and references.

- [x] Float, int, choice and bool parameters with smoothing
- [x] Reactive store tied to `ValueTree`
- [x] Begin and end gestures for automation

## Design questions

❓ **Q1** - **Parameter identity**: Should every parameter have a permanent string ID, with host numeric IDs derived from it by a fixed hash?

➡️ Yes. Parameters can be reordered or renamed without breaking saved sessions.

---

❓ **Q2** - **Tree and parameters**: Should a tree follow the parameters only while an editor is open, on the interface thread?

➡️ Yes. The parameters stay the single source of truth, and the audio thread never touches the tree.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Resolution

### 2026-12-28T18:05:31Z · @issuectl

Float, int, choice and bool parameters, smoothing, gestures, and ParamTree, which ties parameters to a Tree with undo.
