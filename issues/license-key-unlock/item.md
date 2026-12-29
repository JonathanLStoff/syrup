---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@crypto-primitives', '@core-http-client']
---

# Add license keys and online unlocking

**TLDR:** License keys and online unlocking.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [x] `OnlineUnlockStatus`, signed keys, machine IDs, offline and online states

## Design questions

❓ **Q1** - **Server unreachable**: Should a plugin that was unlocked before keep working offline without a time limit?

➡️ Yes. Studio machines are often offline, and a session must open.

---

❓ **Q2** - **License format**: Should a license be readable text with an Ed25519 signature, which can name computers, extra features and an end?

➡️ Yes. The product can then check it without a connection, and the same text works from a server, a file or an email.

---

❓ **Q3** - **Connection**: Should the unlock request refuse servers without HTTPS, except on the same computer?

➡️ Yes. It carries the password of the customer.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2 and Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T19:41:40Z · @claude

syrup-product-unlocking is done (syrup feature product-unlocking). Tests: a license survives a restart, does not work on another computer or product, or after its end; a change of any character is refused; a local server gives a license or refuses; the password is never stored or printed. A copied license is read again offline without a time limit. Setting the clock back makes an ended license work again. Not built for Android here: the HTTP library needs the Android NDK.
