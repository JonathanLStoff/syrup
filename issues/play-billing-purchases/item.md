---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
parent: mobile-iap-and-unlock-ui
blocked_by: ['@storekit-purchases', '@tauri-standalone-shell']
---

# Add Google Play Billing purchases

## Scope

Part of `mobile-iap-and-unlock-ui`, which holds the full goal and references.

- [ ] Play Billing Library v9+ behind the same trait

## Facts

- Needs a Play Console account and a device or emulator with Google Play.

## Design questions

None: it implements the trait and verification rule set in `storekit-purchases`.
