---
created: 2026-12-28
updated: 2026-12-28
type: feature
status: open
priority: normal
blocked_by: ['@ios-native-editor']
---

# Connect native widgets to screen readers on phones

**TLDR:** Lets VoiceOver on iPhones and TalkBack on Android read native SYRUP windows.

## Scope

`crates/syrup-gui-basics/src/access_bridge.rs` has a `system` module for Windows, macOS and Linux. `accesskit_ios` and `accesskit_android` offer the same for phones. A native window has to exist there first, which is `ios-native-editor` for iPhones.

- [ ] VoiceOver on iPhone and iPad
- [ ] TalkBack on Android

## Design questions

❓ **Q1** - **Android windows**: Should TalkBack wait until SYRUP has native windows on Android, because apps there use a web interface today?

➡️ Yes. Web pages already work with TalkBack through the system's web view.

## Decided

- 2026-12-28, Q1: yes, the recommended answer, chosen by the agent under the owner's standing approval.
