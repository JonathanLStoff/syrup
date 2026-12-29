---
created: 2026-12-23
updated: 2026-12-23
type: epic
status: open
priority: low
labels: [core]
---

# Embedded JS Engine, Cryptography, Analytics & Product Unlocking

## Goal

Complete 24-module parity with optional, headless-safe auxiliary crates: `syrup-javascript`, `syrup-cryptography`, `syrup-analytics`, and `syrup-product-unlocking`.

## Scope

- **`syrup-javascript`**: Embedded modern ECMAScript interpreter (`JavascriptEngine`) for user scripting, preset/macro automation, and headless expression evaluation without needing a browser/WebView.
- **`syrup-cryptography`**: Pure-Rust cryptographic primitives — RSA, SHA-256/SHA-512/SHA-1, plus opt-in legacy Blowfish and MD5 (`legacy-crypto`) for 100% backward parity.
- **`syrup-analytics`**: Pluggable analytics event collection, batching, privacy opt-out controls, and custom dispatch destinations.
- **`syrup-product-unlocking`**: Online authentication, signed license key verification, machine fingerprinting hooks, and offline/online unlock state (`OnlineUnlockStatus`).

## Architecture References

- [ADR-0002](../../docs/adr/0002-modular-crates-platforms-and-formats.md)
- [docs/modules.md](../../docs/modules.md)

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `javascript-engine`: Add the embedded JavaScript engine
- `crypto-primitives`: Add cryptographic primitives
- `analytics-events`: Add analytics event collection
- `license-key-unlock`: Add license keys and online unlocking
