---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
parent: mobile-iap-and-unlock-ui
blocked_by: ['@license-key-unlock', '@auv3-export']
---

# Add StoreKit 2 purchases

**TLDR:** In-app purchases on Apple systems.

## Scope

Part of `mobile-iap-and-unlock-ui`, which holds the full goal and references.

- [ ] iOS, iPadOS and macOS: consumables, non-consumables, subscriptions and restore
- [ ] `InAppPurchaseManager` trait

## Facts

- Needs a Mac, an Apple Developer account and App Store Connect products. StoreKit 2 is a Swift API, so a small Swift bridge is required.

## Design questions

❓ **Q1** - **Receipt checks**: Should purchases be verified on the device by default, with a hook for a server check?

➡️ Yes. StoreKit 2 transactions are signed, so a server is optional.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
