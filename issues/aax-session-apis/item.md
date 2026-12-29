---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
---

# Add Pro Tools session features to AAX plugins

## Description

Split from `aax-gui-metering`, whose metering, page tables and editors are built. AAX 2.10 also has `AAX_CTaskAgent` (background tasks that Pro Tools starts), `AAX_CSessionDocumentClient` (reads the session's tempo map and timeline) and PTSL (controls Pro Tools from another program). None of them is wired to SYRUP.

## Design questions

❓ **Q1** - **First session feature**: Which one comes first: session document access, background tasks or PTSL?

➡️ Session document access, because tempo maps help AudioSuite effects. PTSL last, since it controls Pro Tools from outside and is not a plugin feature.

---

❓ **Q2** - **Shape of the API**: Should session access be an optional trait that other formats can also offer (for example from ARA), or an AAX-only type?

➡️ An optional trait in the headless crate, so a plugin does not depend on one format.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.
