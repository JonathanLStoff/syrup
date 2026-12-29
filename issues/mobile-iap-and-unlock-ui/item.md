---
created: 2026-12-24
updated: 2026-12-28
type: story
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core, gui]
---

# Mobile In-App Purchases (StoreKit & Google Play Billing) and turnkey unlock UI

## Goal

Upgrade `syrup-product-unlocking` beyond barebones key-file verification to include **iOS/macOS StoreKit** and **Android Google Play Billing** In-App Purchases, plus turnkey offline/browser license activation and a plug-and-play `@syrup/ui` unlock modal.

## Scope

- **Mobile In-App Purchases**:
  - Native **Apple StoreKit 2** (iOS / iPadOS / macOS AUv3 + Standalone) and **Android Google Play Billing Library (v9+)** adapters behind a unified Rust `InAppPurchaseManager` trait (consumables, non-consumables, subscriptions, restore purchases, receipt verification hooks).
- **Modern Desktop & Hybrid Licensing**:
  - `OnlineUnlockStatus` supporting browser OAuth/magic-link activation, offline signed license files (`Ed25519` + legacy `RSA`), time-limited trials, feature add-ons, and a customizable `<syrup-unlock-modal>` in `@syrup/ui` + native `OnlineUnlockForm` in `syrup-gui-basics`.

## Design questions

None: every design question now sits in the sub-ticket it affects.

## Sub-tickets

- `license-activation-flow`: Add browser and offline license activation
- `storekit-purchases`: Add StoreKit 2 purchases
- `play-billing-purchases`: Add Google Play Billing purchases
- `unlock-form-ui`: Build the unlock dialogs
