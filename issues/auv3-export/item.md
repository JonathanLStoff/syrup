---
created: 2026-12-28
updated: 2026-12-29
type: feature
status: testing
priority: normal
epic: plugin-format-wrappers
labels: [au]
blocked_by: ['@export-macro-descriptor', '@clap-export', '@standalone-runner']
---

# Export plugins as AUv3 app extensions

**TLDR:** Builds Audio Unit v3 plugins for macOS and iOS.

## Scope

Part of `plugin-format-wrappers`, which holds the full goal and references.

- [x] `.appex` for macOS and iOS, inside a container app

## Facts

- Needs a Mac with Xcode, and an Apple Developer account to run on a device.

## Design questions

❓ **Q1** - **Container app**: Should the container app be SYRUP's Standalone build of the same plugin?

➡️ Yes. Apple requires a container app, and the Standalone is already useful by itself.

❓ **Q2** - **iOS app shell**: Should the iOS app use SYRUP's own small UIKit shell instead of `winit`?

➡️ Yes. `winit` 0.30 does not support the scenes that new iOS versions need.

❓ **Q3** - **Oldest systems**: Should AUv3 plugins need iOS 15 and macOS 11?

➡️ Yes.

❓ **Q4** - **Signature**: Should `cargo syrup bundle` sign without naming a developer, until `cli-code-signing` adds certificates?

➡️ Yes. That is enough for the simulator and this Mac. A real iPhone needs a certificate.

❓ **Q5** - **Phone layouts**: Should a window say with `phone` that it has a phone layout, and be made smaller if it has none?

➡️ Yes. A desktop window stays usable that way.

## Decided

- 2026-12-28, Q1: yes, the recommended answer.
- 2026-12-29, Q2 to Q5: yes, chosen by the agent.

## Comments

### 2026-12-29T16:59:24Z · @claude

Works on the iPhone 17 simulator: the extension registers, renders 4.3 s of sound in 1.8 s with no bad samples, restores its state and shows its page. The Standalone app has a phone layout, its settings follow light and dark mode, and seven example pages and the automatic page have layouts for portrait and landscape. Not checked: a real iPhone, iPad, a DAW.

### 2026-12-29T17:26:44Z · @claude

Documented in docs/plugin-formats.md and docs/platforms.md, and make build-ios builds an example for devices and the simulator. The Mac extension passes auval and renders and restores its state in the test host. Signing for real iPhones is in cli-code-signing. Not checked: a real iPhone, iPad, a DAW.
