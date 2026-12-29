---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
parent: mobile-iap-and-unlock-ui
blocked_by: ['@license-key-unlock']
---

# Add browser and offline license activation

**TLDR:** Activates licenses in the browser or offline, including trials.

## Scope

Part of `mobile-iap-and-unlock-ui`, which holds the full goal and references.

- [ ] Browser sign-in and magic links, signed license files, timed trials, feature add-ons

## Design questions

❓ **Q1** - **Signature algorithm default**: Should new SYRUP license key verification default to modern `Ed25519` signatures while retaining `RSA` compatibility for legacy key workflows?

➡️ Yes — default to `Ed25519` for compact, fast, modern keys with `RSA` retained for legacy compatibility.

---

❓ **Q2** - **Expired trial**: When a trial ends, should the plugin still load and keep its settings while muting its output now and then?

➡️ Yes. Sessions stay intact and buying restores them.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-28, Q2: yes, the recommended answer.
