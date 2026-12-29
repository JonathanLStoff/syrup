---
created: 2026-12-23
updated: 2026-12-24
type: epic
status: open
priority: high
labels: [core]
---

# Core Foundation, Events & Reactive Data Structures

## Goal

Build the headless foundational crates (`syrup-core`, `syrup-events`, `syrup-data-structures`) that every other SYRUP crate depends on, enforcing `#![forbid(unsafe_code)]` at the high-level API boundary and zero GUI dependencies.

## Scope

- **`syrup-core`**: UTF/string helpers, real-time-friendly container utilities, memory/leak diagnostics, cross-platform threading/priority primitives, file/directory I/O, JSON & XML parsing/serialization, zip/gzip compression, HTTP client networking (with optional `libcurl` backend on Linux), and structured logging.
- **`syrup-events`**: Main message/event loop abstraction compatible with host-owned DAW event loops and standalone apps, lock-free async message dispatch, coalesced async updaters, and high-resolution timers.
- **`syrup-data-structures`**: Reactive hierarchical `ValueTree`, listener/observer callbacks, serialization (binary/XML/JSON), and transactional `UndoManager` (undo/redo coalescing & grouping).

## Architecture References

- [ADR-0001](../../docs/adr/0001-vision-license-and-atome-foundation.md)
- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `core-foundation`: Build syrup-core files, threads, logging and diagnostics
- `core-json-xml`: Parse and write JSON and XML in syrup-core
- `core-archives`: Read and write zip and gzip archives in syrup-core
- `core-http-client`: Add the syrup-core HTTP client
- `message-loop`: Build the syrup-events message loop
- `event-timers`: Add message-thread and high-resolution timers
- `value-tree`: Build the reactive ValueTree
- `undo-manager`: Add UndoManager transactions over ValueTree

## Comments

### 2026-12-24T20:33:42Z · @antigravity

Scope details confirmed (2026-12-24): include MessageManager::callSync, HighResolutionTimer, ChangeBroadcaster/ChangeListener, ApplicationCommandInfo, Ranges, FixedSizeFunction, machine ID, and Zip64/security hardening (see security-hardening-sbom-pluginval).
