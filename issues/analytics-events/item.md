---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: low
epic: js-crypto-analytics-unlock
labels: [core]
blocked_by: ['@core-http-client', '@core-json-xml']
---

# Add analytics event collection

**TLDR:** Optional usage statistics for apps, with privacy controls.

## Scope

Part of `js-crypto-analytics-unlock`, which holds the full goal and references.

- [x] Batching, offline storage, custom destinations
- [x] Privacy controls

## Design questions

❓ **Q1** - **Consent**: Should analytics send nothing until the user has agreed, instead of sending until they opt out?

➡️ Yes. Several privacy laws require consent first, and users trust it more.

---

❓ **Q2** - **Who sent it**: Should each installation have a random number that a withdrawn consent deletes, and nothing from the hardware?

➡️ Yes. It counts installations without saying whose they are.

---

❓ **Q3** - **Where events go**: Should SYRUP post JSON to a server of the developer or a destination of their own, without support for one certain service?

➡️ Yes. A `Destination` for any service is a few lines.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2 and Q3: yes, chosen by the agent.

## Comments

### 2026-12-29T19:41:40Z · @claude

syrup-analytics is done (syrup feature analytics). Tests: nothing is recorded or sent without consent, a withdrawn consent deletes what waits, events survive a restart without a connection, only the newest batches stay, four windows send 100 events once each, and a local server that is busy at first gets the same batch again. Found on the way: a window could delete the first events right after consent; fixed, with a test. One early run under heavy load failed four tests at once by waiting over 10 seconds. That did not come back in over 500 later runs, and batches are no longer forced onto the disk, but its cause is not proven. Not built for Android here: the HTTP library needs the Android NDK.
