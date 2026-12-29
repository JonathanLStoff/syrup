---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@core-http-client', '@core-json-xml']
---

# Add analytics event collection

**TLDR:** Optional usage statistics for apps, with privacy controls.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [ ] Batching, offline storage, custom destinations
- [ ] Privacy controls

## Design questions

❓ **Q1** - **Consent**: Should analytics send nothing until the user has agreed, instead of sending until they opt out?

➡️ Yes. Several privacy laws require consent first, and users trust it more.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
