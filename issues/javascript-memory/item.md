---
created: 2026-12-29
updated: 2026-12-29
type: improvement
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@javascript-engine']
---

# Use less memory for scripts

**TLDR:** Scripts have no memory limit, so the engine should use little and give it back.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [ ] Measure an idle engine, a typical script and a script that keeps making objects
- [ ] Free the engine when no script needs it
- [ ] Report the memory use, if Boa offers a way to read it
- [ ] Describe in the documentation that memory is not limited

## Facts

- The owner decided on 2026-12-29 that scripts need no memory limit (`javascript-engine`, Q3).
- The documentation of Boa 0.22 shows no way to set or read the memory of its heap.

## Design questions

❓ **Q1** - **Engines for each plugin**: Should an instance make its engine only when the first script runs?

➡️ Yes. Most instances never run a script.
