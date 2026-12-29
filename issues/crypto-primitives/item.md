---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@workspace-crate-layout']
---

# Add cryptographic primitives

**TLDR:** Encryption and signature tools, mainly for licensing.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [ ] RSA, Ed25519, SHA-256, SHA-512 and SHA-1
- [ ] Blowfish and MD5 behind `legacy-crypto`

## Design questions

❓ **Q1** - **Legacy crypto guardrails**: Should Blowfish and MD5 live strictly behind the opt-in `legacy-crypto` Cargo feature with deprecation/non-security doc notes while RSA and SHA-2 remain enabled by default in `syrup-cryptography`?

➡️ Yes — gate Blowfish and MD5 behind `legacy-crypto` so modern consumers cannot accidentally pull insecure primitives.

---

❓ **Q2** - **Crypto crates**: Should this wrap the RustCrypto and `ed25519-dalek` crates instead of new implementations?

➡️ Yes. Hand-written cryptography is a security risk.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
