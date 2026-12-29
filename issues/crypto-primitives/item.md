---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@workspace-crate-layout']
---

# Add cryptographic primitives

**TLDR:** Encryption and signature tools, mainly for licensing.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [x] RSA, Ed25519, SHA-256, SHA-512 and SHA-1
- [x] Blowfish and MD5 behind `legacy-crypto`

## Design questions

❓ **Q1** - **Legacy crypto guardrails**: Should Blowfish and MD5 live strictly behind the opt-in `legacy-crypto` Cargo feature with deprecation/non-security doc notes while RSA and SHA-2 remain enabled by default in `syrup-cryptography`?

➡️ Yes — gate Blowfish and MD5 behind `legacy-crypto` so modern consumers cannot accidentally pull insecure primitives.

---

❓ **Q2** - **Crypto crates**: Should this wrap the RustCrypto and `ed25519-dalek` crates instead of new implementations?

➡️ Yes. Hand-written cryptography is a security risk.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.

## Comments

### 2026-12-29T15:56:22Z · @claude

New crate syrup-cryptography (syrup features cryptography and legacy-crypto). It needs Rust 1.87 because of rsa 0.10. Tested: known vectors for the hashes and Ed25519, RSA signatures (PSS and PKCS #1 v1.5) accepted by OpenSSL and the other way round, Blowfish-CBC equal to OpenSSL, changed messages, signatures and keys refused, RSA below 2048 bits refused. Clippy passes for macOS, iOS and Windows. Not run on Windows, Linux or Android.
