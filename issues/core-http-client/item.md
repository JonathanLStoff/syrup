---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: in-progress
priority: normal
epic: core-events-data
labels: [core]
blocked_by: ['@core-foundation']
---

# Add the syrup-core HTTP client

**TLDR:** Web requests and downloads.

## Scope

Part of `core-events-data`, which holds the full goal and references.

- [ ] Requests, streaming downloads, headers, timeouts, cancellation and progress
- [ ] Optional `libcurl` transport on Linux

## Design questions

❓ **Q1** - **Async runtime posture for `syrup-core` HTTP/I/O**: Should `syrup-core` networking stay synchronous/thread-based by default (matching `atome`'s no-async-runtime design, e.g. `ureq` + optional Linux `libcurl` feature) with an optional `async` adapter feature, or require Tokio?

➡️ Keep `syrup-core` synchronous by default with zero mandatory async runtime (matching `atome`), plus an opt-in `libcurl` Linux transport feature.

---

❓ **Q2** - **Encryption library**: Should HTTPS use the default library of rustls (aws-lc) instead of ring?

➡️ Yes. rustls has marked ring as outdated because it lacks protection against future quantum computers. The cost is that 32-bit Windows builds need NASM and CMake.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer, chosen by the agent under the owner's standing approval.

## Comments

### 2026-12-28T07:18:18Z · @claude

The HTTP client works over ureq (streaming, limits, cancel, progress, atomic downloads). The optional libcurl transport on Linux is still missing.

### 2026-12-28T14:45:08Z · @claude

HTTPS checked against a real site, a bad certificate is refused and cancel works.
